use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::card::ObjectId;

use super::GameState;

/// Where "pass priority until" stops passing for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassStop {
    /// Every spell and ability on the stack has resolved.
    StackEmpty,
    /// The turn the player chose the stop in has ended.
    EndOfTurn,
    /// The next turn of the player has begun.
    NextTurn,
}

/// Passes priority for a player until `stop`, and stops early when the
/// player has something new to decide:
///
/// - a decision of that player, such as a target or a choice;
/// - a spell or ability of another player that was not on the stack when
///   the player chose the stop;
/// - creatures attacking the player or a permanent of that player, unless
///   they were already attacking then.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassUntil {
    pub stop: PassStop,
    pub set_on_turn: u32,
    pub known_stack: BTreeSet<ObjectId>,
    pub attack_known: bool,
}

impl PassUntil {
    /// The stop, with the stack and the attack as the game shows them now.
    pub fn new(stop: PassStop, state: &GameState) -> Self {
        Self {
            stop,
            set_on_turn: state.turn_number,
            known_stack: state.stack.entries().iter().map(|entry| entry.id).collect(),
            attack_known: has_attackers(state),
        }
    }

    pub fn keeps_passing(&self, state: &GameState, player_id: &str) -> bool {
        !self.reached(state, player_id) && !self.interrupted(state, player_id)
    }

    fn reached(&self, state: &GameState, player_id: &str) -> bool {
        let turn_ended = state.turn_number != self.set_on_turn;
        match self.stop {
            PassStop::StackEmpty => state.stack.is_empty(),
            PassStop::EndOfTurn => turn_ended,
            PassStop::NextTurn => turn_ended && state.active_player().id == player_id,
        }
    }

    fn interrupted(&self, state: &GameState, player_id: &str) -> bool {
        let decides = state
            .pending_decision
            .as_ref()
            .is_some_and(|decision| decision.player_id == player_id);
        let new_opponent_entry =
            state.stack.entries().iter().any(|entry| {
                entry.controller != player_id && !self.known_stack.contains(&entry.id)
            });
        let attack_is_new = !self.attack_known || state.turn_number != self.set_on_turn;
        decides || new_opponent_entry || (attack_is_new && is_attacked(state, player_id))
    }
}

fn has_attackers(state: &GameState) -> bool {
    state
        .combat
        .as_ref()
        .is_some_and(|combat| !combat.attackers.is_empty())
}

fn is_attacked(state: &GameState, player_id: &str) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        combat
            .attackers
            .iter()
            .any(|attacker| state.defender_of(&attacker.target).as_deref() == Some(player_id))
    })
}
