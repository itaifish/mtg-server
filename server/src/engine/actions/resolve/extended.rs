use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::ActionError;
use crate::game::ability::Abilities;
use crate::game::card::{CardInstance, CardType, ObjectId, PlayerId};
use crate::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification, RuleEffectKind,
};
use crate::game::effect::extended::{
    EffectMode, ExtendedAnswer, ExtendedEffect, ExtendedValue, ObjectAction, ObjectEpoch,
    ObjectRef, PlayerCost, PlayerRef,
};
use crate::game::effect::{
    target_requirements, Effect, LibraryFilter, PlayerSpec, SearchState, TokenDefinition,
};
use crate::game::event::{object_matches_filters, DamageTarget, PendingTrigger, TriggerEvent};
use crate::game::mana::Color;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, AttackTarget, AttackerInfo, Continuation, DecisionKind, GameState,
    PendingDecision, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::{eval_value, referenced_objects, referenced_players, search_step};

pub(crate) const MOBILIZE_SACRIFICE: &str =
    "Mobilize: sacrifice the Warrior tokens at the beginning of the next end step.";
const WARRIOR: &str = "Warrior";
const WARRIOR_POWER: i32 = 1;
const WARRIOR_TOUGHNESS: i32 = 1;
const ENERGY_PROMPT: &str = "Choose how much {E} to pay";
const SCRY_PROMPT: &str = "Choose the cards to put on the bottom of your library";
const HAND_PROMPT: &str = "Choose a card from the revealed hand";
const ONE_CARD: u32 = 1;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    let continuation =
        |answer| Continuation::new(context.clone(), work.clone(), completion.clone(), answer);
    match effect {
        ExtendedEffect::Continuous {
            target,
            layer,
            modification,
            duration,
        } => {
            let objects = referenced_objects(state, target, context)?;
            add_continuous(
                state,
                context,
                objects,
                *layer,
                modification.clone(),
                duration.clone(),
            );
        }
        ExtendedEffect::DelayedTrigger {
            trigger,
            filters,
            effect,
            description,
        } => {
            state.continuous_effects.add_delayed_trigger(
                context.source_id,
                controller.clone(),
                trigger.clone(),
                filters.clone(),
                effect.clone(),
                description.clone(),
            );
        }
        ExtendedEffect::MayPay {
            cost,
            then,
            description,
        } => {
            if can_pay(state, controller, cost) {
                let pay = ExtendedEffect::PayAndTrigger {
                    cost: cost.clone(),
                    then: then.clone(),
                    description: description.clone(),
                };
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::YesNo,
                    prompt: format!("Pay {}?", cost_text(cost)),
                    continuation: continuation(AnswerContinuation::YesNo {
                        yes: vec![pay.into()],
                        no: vec![],
                    }),
                });
            }
        }
        // CR 603.12: the reflexive ability triggers when the cost is paid.
        ExtendedEffect::PayAndTrigger {
            cost,
            then,
            description,
        } => {
            if pay(state, controller, cost) {
                state.pending_triggers.push(PendingTrigger {
                    source_id: context.source_id,
                    controller: controller.clone(),
                    effect: then.clone(),
                    needs_targets: !target_requirements(then).is_empty(),
                    target_optional: false,
                    description: description.clone(),
                });
            }
        }
        ExtendedEffect::PayAnyAmountOfEnergy { then } => {
            let max = state
                .get_player(controller)
                .map_or(0, |player| player.energy);
            state.pending_decision = Some(PendingDecision {
                player_id: controller.clone(),
                kind: DecisionKind::ChooseNumber { min: 0, max },
                prompt: ENERGY_PROMPT.into(),
                continuation: continuation(AnswerContinuation::Extended(
                    ExtendedAnswer::PayEnergy {
                        then: Box::new(then.clone()),
                    },
                )),
            });
        }
        ExtendedEffect::ChooseModes { min, max, modes } => {
            choose_modes(state, context, *min, *max, modes, work, completion);
        }
        ExtendedEffect::Sacrifice { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.battlefield.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        ExtendedEffect::DamagePlayers { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                let target = DamageTarget::Player(player_id);
                state.deal_damage(context.source_id, target, amount, false);
            }
        }
        ExtendedEffect::ExileGraveyard { player } => {
            for player_id in referenced_players(state, player, context) {
                let cards = state
                    .player_zones
                    .get(&player_id)
                    .map(|zones| zones.graveyard.clone())
                    .unwrap_or_default();
                for card in cards {
                    state.move_object(card, ZoneType::Exile);
                }
            }
        }
        ExtendedEffect::ExileTopOfLibrary {
            player,
            count,
            may_cast,
        } => {
            for player_id in named_players(state, player, context) {
                exile_top_of_library(state, &player_id, *count, may_cast.then_some(controller));
            }
        }
        // CR 701.6a
        ExtendedEffect::CounterSpell { spell } => {
            let spells = match spell {
                ObjectRef::Spec(spec) => referenced_objects(state, spec, context)?,
                ObjectRef::Bound(object_id) => vec![*object_id],
                ObjectRef::EventObject => vec![],
            };
            for object_id in spells {
                if state.stack.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        ExtendedEffect::PlayerCantCastSpells { player } => {
            for player_id in referenced_players(state, player, context) {
                state.add_rule_effect(
                    RuleEffectKind::PlayerCantCastSpells(player_id),
                    Duration::UntilEndOfTurn,
                );
            }
        }
        ExtendedEffect::CreaturesCantAttack => {
            state.add_rule_effect(
                RuleEffectKind::CreaturesCantAttack,
                Duration::UntilEndOfTurn,
            );
        }
        ExtendedEffect::Mobilize { count } => mobilize(state, context, *count),
        ExtendedEffect::Scry { count, player } => {
            let count = eval_value(state, count, context)? as usize;
            let scrying = referenced_players(state, player, context)
                .into_iter()
                .next();
            let top: Vec<SpellTarget> = scrying
                .as_ref()
                .and_then(|player_id| state.player_zones.get(player_id))
                .map(|zones| zones.library.iter().rev().take(count).copied())
                .into_iter()
                .flatten()
                .map(SpellTarget::Object)
                .collect();
            if let (Some(player_id), false) = (scrying, top.is_empty()) {
                state.pending_decision = Some(PendingDecision {
                    player_id,
                    kind: DecisionKind::ChooseObjects {
                        min: 0,
                        max: u32::try_from(top.len()).unwrap_or(u32::MAX),
                        legal: top,
                        reveal_hidden: true,
                        allow_repeats: false,
                    },
                    prompt: SCRY_PROMPT.into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::PutOnBottom,
                    )),
                });
            }
        }
        ExtendedEffect::ChooseFromHand {
            player,
            filters,
            destination,
        } => {
            let revealing = referenced_players(state, player, context)
                .into_iter()
                .next();
            let legal: Vec<SpellTarget> = revealing
                .and_then(|player_id| state.player_zones.get(&player_id))
                .map(|zones| zones.hand.iter().copied())
                .into_iter()
                .flatten()
                .filter(|card| object_matches_filters(state, *card, filters))
                .map(SpellTarget::Object)
                .collect();
            if !legal.is_empty() {
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::ChooseObjects {
                        min: ONE_CARD,
                        max: ONE_CARD,
                        legal,
                        reveal_hidden: true,
                        allow_repeats: false,
                    },
                    prompt: HAND_PROMPT.into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::MoveChosen {
                            destination: *destination,
                        },
                    )),
                });
            }
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            let kicked = state
                .cast_record(context.source_id)
                .is_some_and(|record| record.was_kicked());
            if kicked {
                work.push(then.clone());
            } else if let Some(otherwise) = otherwise {
                work.push(otherwise.clone());
            }
        }
        ExtendedEffect::ExileIfManaValueAtMost { target, limit } => {
            let limit = eval_value(state, limit, context)?;
            for object_id in referenced_objects(state, target, context)? {
                if state.find_zone(object_id).is_some() && state.mana_value(object_id) <= limit {
                    state.move_object(object_id, ZoneType::Exile);
                }
            }
        }
        ExtendedEffect::DeclareTarget { .. } => {}
        ExtendedEffect::AnimateArtifact { target } => {
            for object_id in referenced_objects(state, target, context)? {
                let duration = Duration::UntilNextTurn(controller.clone());
                let affected = AffectedSelector::Objects(vec![object_id]);
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::Type,
                    duration.clone(),
                    affected.clone(),
                    Modification::AddTypes {
                        card_types: vec![CardType::Creature],
                        subtypes: vec![],
                        supertypes: vec![],
                    },
                ));
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::PowerToughnessB,
                    duration,
                    affected,
                    Modification::SetPTToManaValue,
                ));
            }
        }
        ExtendedEffect::WishForArtifact => {
            let artifact = LibraryFilter {
                card_types: vec![CardType::Artifact],
                ..Default::default()
            };
            let mut legal: Vec<SpellTarget> = state
                .player_zones
                .get(controller)
                .map(|zones| {
                    zones
                        .sideboard
                        .iter()
                        .copied()
                        .filter(|id| {
                            state.objects.get(id).is_some_and(|card| {
                                card.owner == *controller && artifact.matches(&card.definition)
                            })
                        })
                        .map(SpellTarget::Object)
                        .collect()
                })
                .unwrap_or_default();
            legal.extend(
                state
                    .exile
                    .iter()
                    .copied()
                    .filter(|id| {
                        state.objects.get(id).is_some_and(|card| {
                            card.owner == *controller && artifact.matches(&card.definition)
                        })
                    })
                    .map(SpellTarget::Object),
            );
            if !legal.is_empty() {
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::ChooseObjects {
                        min: 0,
                        max: 1,
                        legal,
                        reveal_hidden: true,
                        allow_repeats: false,
                    },
                    prompt: "Reveal an artifact card from outside the game or choose one in exile"
                        .into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::WishForArtifact,
                    )),
                });
            }
        }
        ExtendedEffect::SearchLibraryForFreeCast { filter } => {
            let search = SearchState {
                player: PlayerSpec::Controller,
                filter: filter.clone(),
                destination: ZoneType::Exile,
                remaining: u32::MAX,
                reveal: false,
                tapped: false,
                shuffle: true,
                found: vec![],
                may_cast_free: true,
            };
            search_step(state, search, context, work, completion)?;
        }
        ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { counter } => {
            let amount = state
                .objects
                .get(&context.source_id)
                .map_or(0, |card| card.counter_count(counter));
            let victims: Vec<ObjectId> = state
                .battlefield
                .iter()
                .copied()
                .filter(|id| {
                    state.effective_card(*id).is_some_and(|card| {
                        !card.card_types.contains(&CardType::Land)
                            && state.mana_value(*id) == amount
                    }) && !state
                        .has_effective_keyword(*id, &crate::game::keyword::Keyword::Indestructible)
                })
                .collect();
            for object_id in victims {
                state.send_to_graveyard(object_id);
            }
        }
        ExtendedEffect::DestroyOneBasicLandOfEachType => {
            let types = basic_land_types_present(state);
            let legal: Vec<SpellTarget> = state
                .battlefield
                .iter()
                .copied()
                .filter(|id| {
                    state.effective_card(*id).is_some_and(|card| {
                        card.card_types.contains(&CardType::Land)
                            && card
                                .subtypes
                                .iter()
                                .any(|subtype| BASIC_LAND_TYPES.contains(&subtype.as_str()))
                    })
                })
                .map(SpellTarget::Object)
                .collect();
            if !types.is_empty() {
                let count = u32::try_from(types.len()).unwrap_or(u32::MAX);
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::ChooseObjects {
                        min: count,
                        max: count,
                        legal,
                        reveal_hidden: false,
                        allow_repeats: false,
                    },
                    prompt: "Choose a land of each basic land type to destroy".into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::ChooseBasicLands { types },
                    )),
                });
            }
        }
        ExtendedEffect::DevourerUpkeep => {
            let cards: Vec<ObjectId> = state
                .player_zones
                .get(controller)
                .map(|zones| zones.library.iter().rev().take(4).copied().collect())
                .unwrap_or_default();
            if !cards.is_empty() {
                let legal = cards.iter().copied().map(SpellTarget::Object).collect();
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::ChooseObjects {
                        min: 0,
                        max: 1,
                        legal,
                        reveal_hidden: true,
                        allow_repeats: false,
                    },
                    prompt: "Choose a card to put back on top of your library".into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::DevourerKeep {
                            cards,
                            player: controller.clone(),
                        },
                    )),
                });
            }
        }
        ExtendedEffect::ExileNamedCards { player } => {
            let target = referenced_players(state, player, context)
                .into_iter()
                .next();
            if let Some(target) = target {
                let mut names: Vec<String> = crate::cards::all_card_names()
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                names.sort();
                state.pending_decision = Some(PendingDecision {
                    player_id: controller.clone(),
                    kind: DecisionKind::ChooseMode {
                        min: 1,
                        max: 1,
                        options: names.clone(),
                    },
                    prompt: "Choose a card name".into(),
                    continuation: continuation(AnswerContinuation::Extended(
                        ExtendedAnswer::NameChoice {
                            purpose: crate::game::effect::extended::NameChoicePurpose::StoneBrain {
                                player: target,
                            },
                            names,
                        },
                    )),
                });
            }
        }
        ExtendedEffect::ChooseCardName { purpose } => {
            let mut names: Vec<String> = crate::cards::all_card_names()
                .into_iter()
                .map(str::to_string)
                .collect();
            names.sort();
            state.pending_decision = Some(PendingDecision {
                player_id: controller.clone(),
                kind: DecisionKind::ChooseMode {
                    min: 1,
                    max: 1,
                    options: names.clone(),
                },
                prompt: "Choose a card name".into(),
                continuation: continuation(AnswerContinuation::Extended(
                    ExtendedAnswer::NameChoice {
                        purpose: purpose.clone(),
                        names,
                    },
                )),
            });
        }
        ExtendedEffect::OnObjects { objects, action } => {
            for object in objects {
                if !state.is_at_epoch(object) {
                    continue;
                }
                match action {
                    ObjectAction::Sacrifice => state.send_to_graveyard(object.object_id),
                    ObjectAction::ReturnToHand => {
                        state.move_object(object.object_id, ZoneType::Hand);
                    }
                }
            }
        }
    }
    Ok(())
}

pub(super) fn eval(
    state: &GameState,
    value: &ExtendedValue,
    context: &ResolutionContext,
) -> Result<u32, ActionError> {
    Ok(match value {
        ExtendedValue::Times { factor, value } => {
            factor.saturating_mul(eval_value(state, value, context)?)
        }
        ExtendedValue::ColorsOfManaSpent => state
            .cast_record(context.source_id)
            .map_or(0, |record| count(record.colors_spent.len())),
        ExtendedValue::CountersOnSource(counter) => state
            .objects
            .get(&context.source_id)
            .map_or(0, |card| card.counter_count(counter)),
        ExtendedValue::PowerOfTappedCostCreature => state
            .turn_trackers
            .last_cost_tapped_power
            .get(&context.source_id)
            .copied()
            .unwrap_or(0),
    })
}

/// CR 611.2c: a continuous effect from a resolving spell or ability
/// affects the permanents it names as it resolves.
pub(super) fn add_continuous(
    state: &mut GameState,
    context: &ResolutionContext,
    objects: Vec<ObjectId>,
    layer: Layer,
    modification: Modification,
    duration: Duration,
) {
    let affected: Vec<ObjectId> = objects
        .into_iter()
        .filter(|object_id| state.battlefield.contains(object_id))
        .collect();
    if affected.is_empty() {
        return;
    }
    state.add_continuous_effect(ContinuousEffect::new(
        context.source_id,
        layer,
        duration,
        AffectedSelector::Objects(affected),
        modification,
    ));
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

fn can_pay(state: &GameState, player_id: &str, cost: &PlayerCost) -> bool {
    match cost {
        PlayerCost::Energy(amount) => state
            .get_player(player_id)
            .is_some_and(|player| player.energy >= *amount),
        PlayerCost::Life(amount) => state.can_pay_life(player_id, *amount),
    }
}

fn pay(state: &mut GameState, player_id: &str, cost: &PlayerCost) -> bool {
    match cost {
        PlayerCost::Energy(amount) => state.pay_energy(player_id, *amount),
        PlayerCost::Life(amount) => state.pay_life(player_id, *amount),
    }
}

fn cost_text(cost: &PlayerCost) -> String {
    match cost {
        PlayerCost::Energy(amount) => "{E}".repeat(*amount as usize),
        PlayerCost::Life(amount) => format!("{amount} life"),
    }
}

/// CR 700.2: with no more modes than the minimum, there is no choice.
fn choose_modes(
    state: &mut GameState,
    context: &ResolutionContext,
    min: u32,
    max: u32,
    modes: &[EffectMode],
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    let available = count(modes.len());
    if available <= min {
        work.extend(modes.iter().rev().map(|mode| mode.effect.clone()));
        return;
    }
    let answer = AnswerContinuation::ChooseOptions {
        options: modes.iter().map(|mode| mode.effect.clone()).collect(),
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min,
            max: max.min(available),
            options: modes.iter().map(|mode| mode.label.clone()).collect(),
        },
        prompt: format!("Choose between {min} and {max} mode(s)"),
        continuation: Continuation::new(context.clone(), work.clone(), completion.clone(), answer),
    });
}

fn named_players(
    state: &GameState,
    player: &PlayerRef,
    context: &ResolutionContext,
) -> Vec<PlayerId> {
    match player {
        PlayerRef::Spec(spec) => referenced_players(state, spec, context),
        PlayerRef::Bound(player_id) => vec![player_id.clone()],
        PlayerRef::EventPlayer => vec![],
        PlayerRef::DefendingPlayer => defending_player(state, context.source_id)
            .into_iter()
            .collect(),
    }
}

/// CR 506.2: the player that `attacker` attacks, or the controller of the
/// planeswalker or battle that it attacks.
fn defending_player(state: &GameState, attacker: ObjectId) -> Option<PlayerId> {
    let combat = state.combat.as_ref()?;
    let info = combat
        .attackers
        .iter()
        .find(|info| info.object_id == attacker)?;
    match &info.target {
        AttackTarget::Player(player_id) => Some(player_id.clone()),
        AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
    }
}

/// With `may_cast`, that player may cast the exiled cards until end of
/// turn (CR 601.3b).
fn exile_top_of_library(
    state: &mut GameState,
    player_id: &str,
    count: u32,
    may_cast: Option<&PlayerId>,
) {
    for _ in 0..count {
        let top = state
            .player_zones
            .get(player_id)
            .and_then(|zones| zones.library.last().copied());
        let Some(card) = top else {
            return;
        };
        state.move_object(card, ZoneType::Exile);
        if let Some(caster) = may_cast {
            state.add_rule_effect(
                RuleEffectKind::MayCast {
                    object_id: card,
                    player: caster.clone(),
                },
                Duration::UntilEndOfTurn,
            );
        }
    }
}

/// CR 702.181a: creates the Warrior tokens tapped and attacking, and
/// sacrifices them at the beginning of the next end step.
/// CR 508.4: a creature put onto the battlefield attacking was not
/// declared as an attacker, so "whenever a creature attacks" does not
/// trigger for it. It attacks what the source of the ability attacks.
fn mobilize(state: &mut GameState, context: &ResolutionContext, count: u32) {
    let target = state.combat.as_ref().and_then(|combat| {
        combat
            .attackers
            .iter()
            .find(|info| info.object_id == context.source_id)
            .map(|info| info.target.clone())
    });

    let mut tokens: Vec<ObjectEpoch> = vec![];
    for _ in 0..count {
        let token_id = state.new_object_id();
        let token = CardInstance::new(token_id, context.controller.clone(), warrior().into());
        state.objects.insert(token_id, token);
        put_on_battlefield(state, token_id, true);
        if let (Some(combat), Some(target)) = (state.combat.as_mut(), &target) {
            combat.attackers.push(AttackerInfo {
                object_id: token_id,
                target: target.clone(),
            });
        }
        tokens.extend(state.object_epoch(token_id));
    }

    state.continuous_effects.add_delayed_trigger(
        context.source_id,
        context.controller.clone(),
        TriggerEvent::PhaseStarted {
            phase: Phase::Ending(EndingStep::End),
        },
        vec![],
        ExtendedEffect::OnObjects {
            objects: tokens,
            action: ObjectAction::Sacrifice,
        }
        .into(),
        MOBILIZE_SACRIFICE,
    );
}

fn warrior() -> TokenDefinition {
    TokenDefinition {
        name: WARRIOR.into(),
        card_types: vec![CardType::Creature],
        subtypes: vec![WARRIOR.into()],
        colors: vec![Color::Red],
        power: Some(WARRIOR_POWER),
        toughness: Some(WARRIOR_TOUGHNESS),
        keywords: Default::default(),
        abilities: Abilities::default(),
    }
}

pub(super) const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

fn basic_land_types_present(state: &GameState) -> Vec<String> {
    BASIC_LAND_TYPES
        .iter()
        .filter(|land_type| {
            state.battlefield.iter().any(|id| {
                state.effective_card(*id).is_some_and(|card| {
                    card.card_types.contains(&CardType::Land)
                        && card.subtypes.iter().any(|subtype| subtype == *land_type)
                })
            })
        })
        .map(|land_type| (*land_type).to_string())
        .collect()
}
