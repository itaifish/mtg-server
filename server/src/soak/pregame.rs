use std::ops::RangeInclusive;

use rand::seq::{IteratorRandom, SliceRandom};
use rand::Rng;

use crate::engine::actions::pregame::{
    begin_with_opening_hand_permanent, choose_first_player, keep_hand, mulligan, set_ready,
};
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::state::{GameState, GameStatus};

use super::failure::{Failure, FailureKind};

/// A hand with fewer or more lands than this goes back.
const KEEPABLE_LANDS: RangeInclusive<usize> = 2..=5;
const MAX_MULLIGANS: u32 = 2;

fn rejected(action: &str, error: ActionError) -> Failure {
    Failure::new(
        FailureKind::ListedActionRejected,
        format!("{action}: {error}"),
    )
}

/// One lobby or mulligan action through the pregame action functions.
/// Returns a description of it, or `None` when nobody has one to take.
pub(crate) fn step(rng: &mut impl Rng, state: &mut GameState) -> Result<Option<String>, Failure> {
    match state.status {
        GameStatus::WaitingForPlayers => {
            let Some(player) = state
                .players
                .iter()
                .find(|player| !player.pregame.ready)
                .map(|player| player.id.clone())
            else {
                return Ok(None);
            };
            set_ready(state, &player, true).map_err(|error| rejected("readying", error))?;
            Ok(Some(format!("{player} is ready")))
        }
        GameStatus::ChoosingPlayOrder => {
            let Some(chooser) = state.play_order_chooser.clone() else {
                return Ok(None);
            };
            let Some(first) = state.living_turn_order.choose(rng).cloned() else {
                return Ok(None);
            };
            choose_first_player(state, &chooser, &first)
                .map_err(|error| rejected("choosing the first player", error))?;
            Ok(Some(format!("{chooser} chose {first} to go first")))
        }
        GameStatus::ResolvingMulligans => mulligan_or_keep(rng, state),
        GameStatus::InProgress => opening_hand_permanents(state),
        GameStatus::Finished => Ok(None),
    }
}

/// CR 103.6a: once the mulligans are done, put a card that says so from
/// the opening hand onto the battlefield.
fn opening_hand_permanents(state: &mut GameState) -> Result<Option<String>, Failure> {
    if !state.is_before_first_turn() || state.pending_decision.is_some() {
        return Ok(None);
    }
    let candidate = state.living_turn_order.iter().find_map(|player_id| {
        state
            .player_zones
            .get(player_id)
            .and_then(|zones| {
                zones.hand.iter().copied().find(|object_id| {
                    state
                        .objects
                        .get(object_id)
                        .is_some_and(|card| card.definition.casting.opening_hand_battlefield)
                })
            })
            .map(|object_id| (player_id.clone(), object_id))
    });
    let Some((player_id, object_id)) = candidate else {
        return Ok(None);
    };
    let name = state.objects[&object_id].definition.name.clone();
    begin_with_opening_hand_permanent(state, &player_id, object_id)
        .map_err(|error| rejected("beginning with a permanent", error))?;
    Ok(Some(format!("{player_id} begins the game with {name}")))
}

fn mulligan_or_keep(rng: &mut impl Rng, state: &mut GameState) -> Result<Option<String>, Failure> {
    let Some(player) = state
        .living_turn_order
        .iter()
        .find(|id| {
            state
                .get_player(id)
                .is_some_and(|player| !player.pregame.has_kept)
        })
        .cloned()
    else {
        return Ok(None);
    };
    let mulligans = state
        .get_player(&player)
        .map_or(0, |player| player.pregame.mulligan_count);
    let hand: Vec<ObjectId> = state.player_zones[&player].hand.iter().copied().collect();
    let lands = hand
        .iter()
        .filter(|id| {
            state.objects[id]
                .definition
                .card_types
                .contains(&CardType::Land)
        })
        .count();
    if mulligans < MAX_MULLIGANS && !KEEPABLE_LANDS.contains(&lands) {
        mulligan(state, &player).map_err(|error| rejected("taking a mulligan", error))?;
        return Ok(Some(format!("{player} mulligans a {lands}-land hand")));
    }
    let count = usize::try_from(mulligans).unwrap_or(usize::MAX);
    let bottom: Vec<ObjectId> = hand.into_iter().choose_multiple(rng, count);
    keep_hand(state, &player, &bottom).map_err(|error| rejected("keeping", error))?;
    Ok(Some(format!(
        "{player} keeps and puts {count} on the bottom"
    )))
}
