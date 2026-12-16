use std::ops::ControlFlow;

use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastingRules, ExileRequirement};
use crate::game::state::GameState;

use super::payment::ChosenCosts;
use super::{choose_exiled_cards, no_cost_objects, Step};

/// CR 702.66a: whether the caster may delve. A cast names one list of
/// cards to exile, so a spell cast for a cost that exiles cards has no
/// delve.
pub(super) fn delve_applies(rules: &CastingRules, costs: &ChosenCosts) -> bool {
    rules.delve && costs.hand_exile().is_none() && costs.exile_requirement().is_none()
}

/// CR 702.66a: the cards the caster exiles from their graveyard, each of
/// which pays for {1}. `generic` is the generic mana of the total cost
/// (CR 702.66b), or `None` for a spell without delve.
pub(super) fn choose_delve(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    generic: Option<u32>,
) -> Step<Vec<ObjectId>> {
    let Some(generic) = generic else {
        return Ok(ControlFlow::Continue(vec![]));
    };
    if generic == 0 || !has_cards_to_delve(state, player_id, request.object_id) {
        return no_cost_objects(request);
    }
    choose_exiled_cards(state, player_id, request, ExileRequirement::UpTo(generic))
}

fn has_cards_to_delve(state: &GameState, player_id: &str, spell: ObjectId) -> bool {
    state
        .player_zones
        .get(player_id)
        .is_some_and(|zones| zones.graveyard.iter().any(|card| *card != spell))
}
