use std::collections::BTreeSet;

use rand::Rng;

use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::continuous::{class_level_counter, Duration, RuleEffectKind};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::{Effect, PlayerSpec, TargetSpec, Value, ANY_TARGET};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion,
    ResolutionContext,
};
use crate::game::text::number_word;
use crate::game::zone::ZoneType;

use super::continuation;

const OUTSIDE_PROMPT: &str = "Choose a card from outside the game to play this turn";
const BOTTOM_PROMPT: &str = "Choose any number of cards to put on the bottom of your library";
const ONE_CARD: u32 = 1;
const ONE_LEVEL: u32 = 1;
const ONE_MANA: u32 = 1;
const ADD_MANA_PROMPT: &str = "Choose the color of one mana to add";
const ORDINALS: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
const ONE_COLOR: u32 = 1;
const DIVIDED_DAMAGE_PROMPT: &str = "Divide the damage among one or two targets";
/// CR 705.1: a coin has two sides, and each comes up as often as the other.
const COIN_WIN_CHANCE: f64 = 0.5;

/// Effects of the storm decks.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ComboEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    match effect {
        ComboEffect::ImpulseDraw { count } => {
            for card in exile_top(state, controller, *count) {
                may_play(
                    state,
                    card,
                    controller,
                    until_end_of_next_turn(state, controller),
                );
            }
        }
        ComboEffect::ExileHandThenDraw => {
            let hand = hand_of(state, controller);
            let mut exiled = 0;
            for card in hand {
                state.move_object(card, ZoneType::Exile);
                if state.exile.contains(&card) {
                    exiled += 1;
                    may_play(
                        state,
                        card,
                        controller,
                        until_end_of_next_turn(state, controller),
                    );
                }
            }
            state.draw_cards(controller, exiled);
        }
        ComboEffect::GrantFlashback { card_types } => {
            grant_flashback(state, controller, card_types);
        }
        ComboEffect::PlayFromOutsideTheGame => {
            ask_outside_card(state, context, work, completion);
        }
        ComboEffect::BringFromOutside { object_id } => {
            bring_from_outside(state, controller, *object_id);
        }
        ComboEffect::BottomAnyNumberThenDraw { extra } => {
            let hand = hand_of(state, controller);
            work.push(
                ComboEffect::DrawForBottomed {
                    hand_before: count(hand.len()),
                    extra: *extra,
                }
                .into(),
            );
            if !hand.is_empty() {
                ask_bottom(state, hand, context, work, completion);
            }
        }
        ComboEffect::DrawForBottomed { hand_before, extra } => {
            let bottomed = hand_before.saturating_sub(count(state.hand_size(controller)));
            state.draw_cards(controller, bottomed + extra);
        }
        ComboEffect::FlipCoin { won, lost } => {
            // CR 705.2: the player who flips the coin wins or loses it.
            let branch = if state.rng.gen_bool(COIN_WIN_CHANCE) {
                won
            } else {
                lost
            };
            work.push((**branch).clone());
        }
        ComboEffect::ExileTopMayCastFree { count, card_types } => {
            for card in exile_top(state, controller, *count) {
                let castable = has_one_of_types(state, card, card_types);
                if let Some(object) = state.object_epoch(card).filter(|_| castable) {
                    state.add_rule_effect(
                        RuleEffectKind::MayCastFree {
                            object,
                            player: controller.clone(),
                            mana_value_below: None,
                        },
                        Duration::UntilEndOfTurn,
                    );
                }
            }
        }
        ComboEffect::SpellsCostLessUntilNextTurn { card_types, amount } => {
            state.add_rule_effect(
                RuleEffectKind::SpellsCostLess {
                    player: controller.clone(),
                    card_types: card_types.clone(),
                    amount: *amount,
                },
                Duration::UntilNextTurn(controller.clone()),
            );
        }
        ComboEffect::GainClassLevel => {
            state.put_counters(context.source_id, class_level_counter(), ONE_LEVEL);
        }
        ComboEffect::AddManaAnyColor {
            remaining,
            player,
            added,
        } => {
            let count = ManaCount {
                remaining: *remaining,
                added: *added,
            };
            add_one_mana_of_any_color(state, context, work, completion, count, player)?;
        }
        ComboEffect::DividedDamage {
            amount,
            max_targets,
        } => {
            ask_divided_damage_targets(state, context, work, completion, *amount, *max_targets);
        }
        ComboEffect::DividedDamageAmong {
            amount, targets, ..
        } => {
            let declared: Vec<Option<SpellTarget>> = targets
                .iter()
                .filter_map(|target| match target {
                    TargetSpec::Chosen { index, .. } => context.targets.get(*index).cloned(),
                    TargetSpec::Each(_) | TargetSpec::Source => None,
                })
                .collect();
            state.deal_declared_divided_damage(context.source_id, *amount, &declared);
        }
    }
    Ok(())
}

/// CR 105.1, 106.1b: the five colors. Colorless is not a color, so "mana of
/// any color" never adds it.
const MANA_COLORS: [(&str, ManaType); 5] = [
    ("White", ManaType::White),
    ("Blue", ManaType::Blue),
    ("Black", ManaType::Black),
    ("Red", ManaType::Red),
    ("Green", ManaType::Green),
];

#[derive(Clone, Copy)]
struct ManaCount {
    remaining: u32,
    added: u32,
}

/// "Choose the color of one mana to add", or "Choose the color of the
/// second of two mana to add" when the effect adds more than one.
fn add_mana_prompt(count: ManaCount) -> String {
    let total = count.added + count.remaining;
    if total == ONE_MANA {
        return ADD_MANA_PROMPT.into();
    }
    let position = usize::try_from(count.added)
        .ok()
        .and_then(|index| ORDINALS.get(index))
        .map_or_else(|| (count.added + 1).to_string(), |word| (*word).to_string());
    format!(
        "Choose the color of the {position} of {} mana to add",
        number_word(total)
    )
}

/// CR 106.1: one mana of a color the player chooses. With more than one
/// mana to add, the next choice waits on the same effect.
fn add_one_mana_of_any_color(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    count: ManaCount,
    player: &PlayerSpec,
) -> Result<(), ActionError> {
    let ManaCount { remaining, added } = count;
    if remaining == 0 {
        return Ok(());
    }
    let mut options = vec![];
    let mut labels = vec![];
    for (label, mana_type) in MANA_COLORS {
        let mut effect = vec![Effect::AddMana {
            mana_type,
            amount: Value::Constant(ONE_MANA),
            player: player.clone(),
        }];
        if remaining > 1 {
            effect.push(
                ComboEffect::AddManaAnyColor {
                    remaining: remaining - 1,
                    player: player.clone(),
                    added: added + 1,
                }
                .into(),
            );
        }
        labels.push(label.to_string());
        options.push(Effect::Sequence(effect));
    }
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE_COLOR,
            max: ONE_COLOR,
            options: labels,
        },
        prompt: add_mana_prompt(count),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
    Ok(())
}

/// CR 119.1a: the damage of a source is divided as its controller chooses
/// among the targets. The total is not cut.
fn ask_divided_damage_targets(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
    amount: u32,
    max_targets: u32,
) {
    let legal = legal_targets_from(
        state,
        &context.controller,
        Some(context.source_id),
        &ANY_TARGET,
    );
    if legal.is_empty() {
        return;
    }
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: ONE_CARD,
            max: max_targets,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: DIVIDED_DAMAGE_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::Extended(ExtendedAnswer::DividedDamage { amount }),
        ),
    });
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn until_end_of_next_turn(state: &GameState, player: &PlayerId) -> Duration {
    Duration::UntilEndOfNextTurn {
        player: player.clone(),
        made_on: state.turn_number,
    }
}

fn hand_of(state: &GameState, player: &PlayerId) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player)
        .map(|zones| zones.hand.iter().copied().collect())
        .unwrap_or_default()
}

fn has_one_of_types(state: &GameState, card: ObjectId, card_types: &[CardType]) -> bool {
    state.objects.get(&card).is_some_and(|card| {
        card_types
            .iter()
            .any(|card_type| card.definition.card_types.contains(card_type))
    })
}

/// Exiles the top `count` cards of the library and returns the ones that
/// reached exile.
fn exile_top(state: &mut GameState, player: &PlayerId, count: u32) -> Vec<ObjectId> {
    let mut exiled = vec![];
    for _ in 0..count {
        let top = state
            .player_zones
            .get(player)
            .and_then(|zones| zones.library.last().copied());
        let Some(card) = top else {
            break;
        };
        state.move_object(card, ZoneType::Exile);
        if state.exile.contains(&card) {
            exiled.push(card);
        }
    }
    exiled
}

/// CR 305.1, 601.3b: the player may play the exiled card for `duration`.
fn may_play(state: &mut GameState, card: ObjectId, player: &PlayerId, duration: Duration) {
    if let Some(object) = state.object_epoch(card) {
        state.add_rule_effect(
            RuleEffectKind::MayPlay {
                object,
                player: player.clone(),
            },
            duration,
        );
    }
}

/// CR 702.34a: each card of `card_types` in the graveyard as the effect
/// resolves gains flashback until end of turn.
fn grant_flashback(state: &mut GameState, player: &PlayerId, card_types: &[CardType]) {
    let graveyard = state
        .player_zones
        .get(player)
        .map(|zones| zones.graveyard.clone())
        .unwrap_or_default();
    for card in graveyard {
        if !has_one_of_types(state, card, card_types) {
            continue;
        }
        if let Some(object) = state.object_epoch(card) {
            state.add_rule_effect(
                RuleEffectKind::GrantedFlashback {
                    object,
                    player: player.clone(),
                },
                Duration::UntilEndOfTurn,
            );
        }
    }
}

/// CR 400.11b: the controller chooses one of the cards in their sideboard,
/// by name, or chooses none.
fn ask_outside_card(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let sideboard = state
        .player_zones
        .get(&context.controller)
        .map(|zones| zones.sideboard.clone())
        .unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut names = vec![];
    let mut options = vec![];
    for object_id in sideboard {
        let Some(card) = state.objects.get(&object_id) else {
            continue;
        };
        if seen.insert(card.definition.name.clone()) {
            names.push(card.definition.name.clone());
            options.push(ComboEffect::BringFromOutside { object_id }.into());
        }
    }
    if options.is_empty() {
        return;
    }
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: 0,
            max: ONE_CARD,
            options: names,
        },
        prompt: OUTSIDE_PROMPT.into(),
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::ChooseOptions { options },
        ),
    });
}

/// CR 400.11b: the card comes into the game in exile, where its owner may
/// play it this turn. A card that is not played goes back outside the game
/// in the cleanup step.
fn bring_from_outside(state: &mut GameState, player: &PlayerId, object_id: ObjectId) {
    let removed = state
        .player_zones
        .get_mut(player)
        .is_some_and(|zones| zones.sideboard.remove(&object_id));
    if !removed {
        return;
    }
    state.move_object(object_id, ZoneType::Exile);
    let Some(object) = state.object_epoch(object_id) else {
        return;
    };
    for kind in [
        RuleEffectKind::MayPlay {
            object,
            player: player.clone(),
        },
        RuleEffectKind::FromOutsideTheGame {
            object,
            player: player.clone(),
        },
    ] {
        state.add_rule_effect(kind, Duration::UntilEndOfTurn);
    }
}

fn ask_bottom(
    state: &mut GameState,
    hand: Vec<ObjectId>,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let answer = AnswerContinuation::Extended(ExtendedAnswer::BottomFromHand);
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: 0,
            max: count(hand.len()),
            legal: hand.into_iter().map(SpellTarget::Object).collect(),
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: BOTTOM_PROMPT.into(),
        continuation: continuation(context, work, completion, answer),
    });
}
