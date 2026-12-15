use crate::cards::all_card_names;
use crate::engine::actions::ActionError;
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

use super::super::refs::{eval_value, referenced_players};
use super::{continuation, count, unhandled};

const SCRY_PROMPT: &str = "Choose the cards to put on the bottom of your library";
const HAND_PROMPT: &str = "Choose a card from the revealed hand";
const WISH_PROMPT: &str = "Reveal an artifact card from outside the game or choose one in exile";
const DEVOURER_PROMPT: &str = "Choose a card to put back on top of your library";
const CARD_NAME_PROMPT: &str = "Choose a card name";
const ONE_CARD: u32 = 1;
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
        ExtendedEffect::ChooseModes { min, max, modes } => {
            choose_modes(state, context, *min, *max, modes, work, completion);
        }
        ExtendedEffect::Scry { count, player } => {
            scry(state, count, player, context, resume)?;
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
        ExtendedEffect::ChooseCardName { purpose } => {
            ask_card_name(state, controller, purpose.clone(), resume);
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
    if legal.is_empty() {
        return;
    }
    let answer = ExtendedAnswer::MoveChosen { destination };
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

fn ask_card_name(
    state: &mut GameState,
    controller: &PlayerId,
    purpose: NameChoicePurpose,
    resume: impl FnOnce(AnswerContinuation) -> Continuation,
) {
    let mut names: Vec<String> = all_card_names().into_iter().map(str::to_string).collect();
    names.sort();
    state.pending_decision = Some(PendingDecision {
        player_id: controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: ONE_CARD,
            max: ONE_CARD,
            options: names.clone(),
        },
        prompt: CARD_NAME_PROMPT.into(),
        continuation: resume(AnswerContinuation::Extended(ExtendedAnswer::NameChoice {
            purpose,
            names,
        })),
    });
}
