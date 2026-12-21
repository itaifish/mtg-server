use std::collections::BTreeMap;

use crate::engine::actions::{check_state_and_triggers, process_auto_passes, ActionError};
use crate::game::card::{ObjectId, PlayerId, Supertype};
use crate::game::continuous::while_frozen;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

const NOT_A_LEGEND_CHOICE: &str = "the answer must name the legendary permanent to keep";
const KEEP_ONE: u32 = 1;

/// CR 704.5j: when a player controls two or more legendary permanents with
/// the same name, that player chooses one to keep. A player who left the game
/// cannot choose, so the one that has been on the battlefield longest stays.
/// Returns whether a permanent was put into a graveyard.
pub(super) fn apply(state: &mut GameState) -> bool {
    for ((controller, name), mut ids) in legend_groups(state) {
        if ids.len() < 2 {
            continue;
        }
        ids.sort_by_key(|id| {
            (
                state.objects.get(id).map_or(0, |card| card.zone_timestamp),
                *id,
            )
        });
        if state.living_turn_order.contains(&controller) {
            state.pending_decision = Some(legend_decision(controller, &name, &ids));
            return false;
        }
        for id in ids.into_iter().skip(1) {
            state.send_to_graveyard(id);
        }
        return true;
    }
    false
}

fn legend_groups(state: &GameState) -> BTreeMap<(PlayerId, String), Vec<ObjectId>> {
    while_frozen(state, || gather_legend_groups(state))
}

fn gather_legend_groups(state: &GameState) -> BTreeMap<(PlayerId, String), Vec<ObjectId>> {
    let mut groups: BTreeMap<(PlayerId, String), Vec<ObjectId>> = BTreeMap::new();
    for id in &state.battlefield {
        let Some(card) = state.objects.get(id) else {
            continue;
        };
        let is_legendary = state
            .effective_card(*id)
            .is_some_and(|effective| effective.supertypes.contains(&Supertype::Legendary));
        if is_legendary {
            groups
                .entry((card.controller().clone(), card.definition.name.clone()))
                .or_default()
                .push(*id);
        }
    }
    groups
}

fn legend_decision(controller: PlayerId, name: &str, ids: &[ObjectId]) -> PendingDecision {
    PendingDecision {
        player_id: controller,
        kind: DecisionKind::ChooseObjects {
            min: KEEP_ONE,
            max: KEEP_ONE,
            legal: ids.iter().copied().map(SpellTarget::Object).collect(),
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: format!("Legend rule: choose the {name} to keep"),
        continuation: Continuation::after(AnswerContinuation::LegendRule),
    }
}

/// CR 704.5j: the chosen permanent stays, and the rest go to their owners'
/// graveyards.
pub(crate) fn answer_legend_rule(
    state: &mut GameState,
    decision: &PendingDecision,
    answer: DecisionAnswer,
) -> Result<(), ActionError> {
    let (DecisionKind::ChooseObjects { legal, .. }, DecisionAnswer::Objects(kept)) =
        (&decision.kind, answer)
    else {
        return Err(ActionError::Illegal(NOT_A_LEGEND_CHOICE.into()));
    };
    state.pending_decision = None;
    for candidate in legal {
        let SpellTarget::Object(id) = candidate else {
            continue;
        };
        if !kept.contains(candidate) && state.battlefield.contains(id) {
            state.send_to_graveyard(*id);
        }
    }
    state.record_action();
    check_state_and_triggers(state);
    process_auto_passes(state)
}
