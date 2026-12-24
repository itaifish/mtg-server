use rand::seq::{IteratorRandom, SliceRandom};
use rand::Rng;

use crate::action::GameAction;
use crate::engine::actions::pregame::{
    begin_with_opening_hand_permanent, choose_first_player, keep_hand, may_begin_with, mulligan,
    revealable_opening_hand_cards, set_ready,
};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::state::{GameState, GameStatus};

use super::failure::{Failure, FailureKind};
use super::opening_hand::ManaCount;

const MAX_MULLIGANS: u32 = 2;

fn rejected(action: &str, error: ActionError) -> Failure {
    Failure::new(
        FailureKind::ListedActionRejected,
        format!("{action}: {error}"),
    )
}

/// One lobby or mulligan action through the pregame action functions.
/// Returns a description of it, or `None` when nobody has one to take.
pub fn step(rng: &mut impl Rng, state: &mut GameState) -> Result<Option<String>, Failure> {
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
                zones
                    .hand
                    .iter()
                    .copied()
                    .find(|object_id| may_begin_with(state, player_id, *object_id))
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

/// What the mulligan heuristic does with a player's opening hand.
enum HandChoice {
    Mulligan { lands: usize, mana: usize },
    Keep { bottom: Vec<ObjectId> },
}

/// CR 103.5: a hand the deck cannot play from goes back, at most
/// `MAX_MULLIGANS` times. A kept hand loses one random card for each
/// mulligan taken.
fn hand_choice(rng: &mut impl Rng, state: &GameState, player: &str) -> HandChoice {
    let mulligans = state
        .get_player(player)
        .map_or(0, |player| player.pregame.mulligan_count);
    let hand: Vec<ObjectId> = state.player_zones[player].hand.iter().copied().collect();
    let zones = &state.player_zones[player];
    let definition = |id: &ObjectId| &state.objects[id].definition;
    let hand_count = ManaCount::of(hand.iter().map(definition));
    let deck_count = ManaCount::of(zones.library.iter().chain(&zones.hand).map(definition));
    if mulligans < MAX_MULLIGANS && !hand_count.is_keepable(deck_count) {
        return HandChoice::Mulligan {
            lands: hand_count.lands,
            mana: hand_count.mana,
        };
    }
    let count = usize::try_from(mulligans).unwrap_or(usize::MAX);
    HandChoice::Keep {
        bottom: hand.into_iter().choose_multiple(rng, count),
    }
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
    match hand_choice(rng, state, &player) {
        HandChoice::Mulligan { lands, mana } => {
            mulligan(state, &player).map_err(|error| rejected("taking a mulligan", error))?;
            Ok(Some(format!(
                "{player} mulligans a hand with {lands} lands and {mana} mana cards"
            )))
        }
        HandChoice::Keep { bottom } => {
            keep_hand(state, &player, &bottom).map_err(|error| rejected("keeping", error))?;
            Ok(Some(format!(
                "{player} keeps and puts {} on the bottom",
                bottom.len()
            )))
        }
    }
}

/// The pregame action the heuristic takes for `player_id` now, as the action
/// a server logs. Nothing is applied. The player takes the first turn when
/// the choice is that player's, takes a mulligan or keeps like `step`, and
/// then reveals or begins with each card of the opening hand that allows it
/// (CR 103.6). `None` when the game does not wait on that player for one of
/// these.
pub fn action_for(rng: &mut impl Rng, state: &GameState, player_id: &str) -> Option<GameAction> {
    match state.status {
        GameStatus::ChoosingPlayOrder => (state.play_order_chooser.as_deref() == Some(player_id))
            .then(|| GameAction::ChooseFirstPlayer {
                first_player_id: player_id.to_string(),
            }),
        GameStatus::ResolvingMulligans => {
            let waits = state
                .get_player(player_id)
                .is_some_and(|player| !player.pregame.has_kept);
            waits.then(|| match hand_choice(rng, state, player_id) {
                HandChoice::Mulligan { .. } => GameAction::Mulligan,
                HandChoice::Keep { bottom } => GameAction::KeepHand {
                    cards_to_bottom: bottom,
                },
            })
        }
        GameStatus::InProgress if state.pending_decision.is_none() => {
            revealable_opening_hand_cards(state, player_id)
                .first()
                .map(|object_id| GameAction::RevealOpeningHand {
                    object_id: *object_id,
                })
        }
        GameStatus::InProgress | GameStatus::WaitingForPlayers | GameStatus::Finished => None,
    }
}
