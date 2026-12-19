use crate::engine::actions::card_name::ask_card_name;
use crate::engine::actions::ActionError;
use crate::engine::triggers::mode_max;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::effect::extended::{
    EffectMode, ExtendedAnswer, ExtendedEffect, NameChoicePurpose,
};
use crate::game::effect::{Effect, Filter, LibraryFilter, PlayerSpec, Value};
use crate::game::event::object_matches_filters;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::choose_one;
use super::super::refs::{eval_value, referenced_objects, referenced_players};
use super::{continuation, count, unhandled};

const SCRY_PROMPT: &str = "Choose the cards to put on the bottom of your library";
const HAND_PROMPT: &str = "Choose a card from the revealed hand";
const WISH_PROMPT: &str = "Reveal an artifact card from outside the game or choose one in exile";
const DEVOURER_PROMPT: &str = "Choose a card to put back on top of your library";
const ONE_CARD: u32 = 1;
const LOOK_PROMPT: &str = "Look at the top card of the library";
const DEVOURER_LOOK_COUNT: usize = 4;

/// Effects that ask a player to choose modes, cards or a card name.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = &context.controller;
    let resume = |answer| continuation(context, work, completion, answer);
    match effect {
        ExtendedEffect::ChooseModes {
            min,
            max,
            modes,
            raised_max,
        } => {
            let max = mode_max(
                state,
                *max,
                raised_max.as_ref(),
                controller,
                context.source_id,
            );
            choose_modes(state, context, *min, max, modes, work, completion);
        }
        ExtendedEffect::Scry { count, player } => {
            scry(state, count, player, context, resume)?;
        }
        ExtendedEffect::LookAtTopOfLibrary { player } => {
            look_at_top(state, player, context, resume);
        }
        ExtendedEffect::ChooseFromHand {
            player,
            filters,
            destination,
        } => choose_from_hand(state, player, filters, *destination, context, resume),
        ExtendedEffect::WishForArtifact => wish_for_artifact(state, controller, resume),
        ExtendedEffect::DevourerUpkeep => devourer_upkeep(state, controller, resume),
        ExtendedEffect::ExileNamedCards { player } => {
            let target = referenced_players(state, player, context)
                .into_iter()
                .next();
            if let Some(target) = target {
                let purpose = NameChoicePurpose::StoneBrain { player: target };
                ask_card_name(state, controller, purpose, resume);
            }
        }
        ExtendedEffect::PutSpellOnLibrary { target } => {
            let Some(object_id) = referenced_objects(state, target, context)?
                .into_iter()
                .next()
            else {
                return Ok(());
            };
            let Some(owner) = state.objects.get(&object_id).map(|card| card.owner.clone()) else {
                return Ok(());
            };
            let top: Effect = ExtendedEffect::PutObjectOnLibrary {
                object_id,
                bottom: false,
            }
            .into();
            let bottom: Effect = ExtendedEffect::PutObjectOnLibrary {
                object_id,
                bottom: true,
            }
            .into();
            state.pending_decision = Some(choose_one(
                owner,
                "Put the spell on the top or bottom of your library",
                vec!["Top".into(), "Bottom".into()],
                vec![top, bottom],
            ));
        }
        ExtendedEffect::PutObjectOnLibrary { object_id, bottom } => {
            if state.find_zone(*object_id).is_none() {
                return Ok(());
            }
            state.move_object(*object_id, ZoneType::Library);
            if *bottom {
                for zones in state.player_zones.values_mut() {
                    if let Some(index) = zones.library.iter().position(|id| id == object_id) {
                        zones.library.remove(index);
                        zones.library.insert(0, *object_id);
                        break;
                    }
                }
            }
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}

fn pick_objects(min: u32, max: u32, legal: Vec<SpellTarget>, reveal_hidden: bool) -> DecisionKind {
    DecisionKind::ChooseObjects {
        min,
        max,
        legal,
        reveal_hidden,
        allow_repeats: false,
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
        continuation: continuation(context, work, completion, answer),
    });
}

fn scry(
    state: &mut GameState,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) -> Result<(), ActionError> {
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
        let max = u32::try_from(top.len()).unwrap_or(u32::MAX);
        state.pending_decision = Some(PendingDecision {
            player_id,
            kind: pick_objects(0, max, top, true),
            prompt: SCRY_PROMPT.into(),
            continuation: resume(AnswerContinuation::Extended(ExtendedAnswer::PutOnBottom)),
        });
    }
    Ok(())
}

fn choose_from_hand(
    state: &mut GameState,
    player: &PlayerSpec,
    filters: &[Filter],
    destination: ZoneType,
    context: &ResolutionContext,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let Some(revealing) = referenced_players(state, player, context)
        .into_iter()
        .next()
    else {
        return;
    };
    let revealed: Vec<ObjectId> = state
        .player_zones
        .get(&revealing)
        .map(|zones| zones.hand.iter().copied().collect())
        .unwrap_or_default();
    state.log_revealed(&revealing, &revealed);
    let legal: Vec<SpellTarget> = revealed
        .iter()
        .copied()
        .filter(|card| object_matches_filters(state, *card, filters))
        .map(SpellTarget::Object)
        .collect();
    if legal.is_empty() {
        return;
    }
    let answer = ExtendedAnswer::MoveChosenFromRevealed {
        destination,
        revealed,
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: pick_objects(ONE_CARD, ONE_CARD, legal, true),
        prompt: HAND_PROMPT.into(),
        continuation: resume(AnswerContinuation::Extended(answer)),
    });
}

fn wish_for_artifact(
    state: &mut GameState,
    controller: &PlayerId,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let artifact = LibraryFilter {
        card_types: vec![CardType::Artifact],
        ..Default::default()
    };
    let is_wishable = |id: &ObjectId| {
        state
            .objects
            .get(id)
            .is_some_and(|card| card.owner == *controller && artifact.matches(&card.definition))
    };
    let sideboard = state
        .player_zones
        .get(controller)
        .map(|zones| zones.sideboard.clone())
        .unwrap_or_default();
    // CR 406.3: an exiled card is face up unless an effect exiles it face
    // down. No effect in the engine does, so every card in exile is a
    // "face-up card in exile".
    let legal: Vec<SpellTarget> = sideboard
        .iter()
        .chain(state.exile.iter())
        .copied()
        .filter(is_wishable)
        .map(SpellTarget::Object)
        .collect();
    if legal.is_empty() {
        return;
    }
    state.pending_decision = Some(PendingDecision {
        player_id: controller.clone(),
        kind: pick_objects(0, ONE_CARD, legal, true),
        prompt: WISH_PROMPT.into(),
        continuation: resume(AnswerContinuation::Extended(
            ExtendedAnswer::WishForArtifact,
        )),
    });
}

fn devourer_upkeep(
    state: &mut GameState,
    controller: &PlayerId,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let cards: Vec<ObjectId> = state
        .player_zones
        .get(controller)
        .map(|zones| {
            zones
                .library
                .iter()
                .rev()
                .take(DEVOURER_LOOK_COUNT)
                .copied()
                .collect()
        })
        .unwrap_or_default();
    if cards.is_empty() {
        return;
    }
    let legal = cards.iter().copied().map(SpellTarget::Object).collect();
    let answer = ExtendedAnswer::DevourerKeep {
        cards,
        player: controller.clone(),
    };
    state.pending_decision = Some(PendingDecision {
        player_id: controller.clone(),
        kind: pick_objects(0, ONE_CARD, legal, true),
        prompt: DEVOURER_PROMPT.into(),
        continuation: resume(AnswerContinuation::Extended(answer)),
    });
}

/// The controller sees the top card of the player's library. The decision
/// shows the card and takes no choice.
fn look_at_top(
    state: &mut GameState,
    player: &PlayerSpec,
    context: &ResolutionContext,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let top = referenced_players(state, player, context)
        .first()
        .and_then(|player_id| state.player_zones.get(player_id))
        .and_then(|zones| zones.library.last().copied());
    let Some(top) = top else {
        return;
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: 0,
            max: 0,
            legal: vec![SpellTarget::Object(top)],
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: LOOK_PROMPT.into(),
        continuation: resume(AnswerContinuation::Continue),
    });
}
