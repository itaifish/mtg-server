use crate::game::card::{ObjectId, PlayerId};
use crate::game::effect::Effect;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

/// The card name shown in a prompt, or `Object <id>` for an object that is gone.
pub(super) fn object_name(state: &GameState, object_id: ObjectId) -> String {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.clone())
        .unwrap_or_else(|| format!("Object {object_id}"))
}

pub(super) fn object_names(state: &GameState, objects: &[ObjectId]) -> Vec<String> {
    objects
        .iter()
        .map(|object_id| object_name(state, *object_id))
        .collect()
}

/// A decision to pick exactly one option. The effect at the same index as
/// the chosen option resolves next.
pub(super) fn choose_one(
    player_id: PlayerId,
    prompt: impl Into<String>,
    options: Vec<String>,
    effects: Vec<Effect>,
) -> PendingDecision {
    choose_one_then(
        player_id,
        prompt,
        options,
        Continuation::after(AnswerContinuation::ChooseOptions { options: effects }),
    )
}

pub(super) fn choose_one_then(
    player_id: PlayerId,
    prompt: impl Into<String>,
    options: Vec<String>,
    continuation: Continuation,
) -> PendingDecision {
    PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: prompt.into(),
        continuation,
    }
}

pub(super) fn yes_no(
    player_id: PlayerId,
    prompt: impl Into<String>,
    yes: Vec<Effect>,
    no: Vec<Effect>,
) -> PendingDecision {
    PendingDecision {
        player_id,
        kind: DecisionKind::YesNo,
        prompt: prompt.into(),
        continuation: Continuation::after(AnswerContinuation::YesNo { yes, no }),
    }
}
