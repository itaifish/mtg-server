use serde::{Deserialize, Serialize};

use crate::game::phases_and_steps::Phase;

use super::pass_until::PassUntil;
use super::{GameState, GameStatus, Player};

/// When the server passes priority on a player's behalf.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutoPassMode {
    #[default]
    None,
    UntilPhase(Phase),
    /// Passes until something goes on the stack or the turn that was current
    /// when the mode was set ends.
    UntilStackOrTurn {
        set_on_turn: u32,
    },
    Until(PassUntil),
}

impl GameState {
    /// CR 117
    pub fn priority_player(&self) -> &Player {
        let id = &self.living_turn_order[self.priority_index];
        self.get_player(id).expect("priority player must exist")
    }

    pub fn has_priority(&self, player_id: &str) -> bool {
        self.status == GameStatus::InProgress && self.priority_player().id == player_id
    }

    pub fn should_auto_pass(&self, player_id: &str) -> bool {
        let player = match self.get_player(player_id) {
            Some(p) => p,
            None => return false,
        };
        match &player.auto_pass {
            AutoPassMode::None => false,
            AutoPassMode::UntilPhase(target_phase) => self.phase != *target_phase,
            AutoPassMode::UntilStackOrTurn { set_on_turn } => {
                self.stack.is_empty() && self.turn_number == *set_on_turn
            }
            AutoPassMode::Until(pass_until) => pass_until.keeps_passing(self, player_id),
        }
    }

    pub fn clear_auto_pass(&mut self, player_id: &str) {
        self.set_auto_pass(player_id, AutoPassMode::None);
    }

    pub fn set_auto_pass(&mut self, player_id: &str, mode: AutoPassMode) {
        if let Some(player) = self.get_player_mut(player_id) {
            player.auto_pass = mode;
        }
    }

    /// CR 117.3a, 117.3b: the active player receives priority at the start of
    /// a step and after a spell or ability resolves. The round of passing
    /// starts over.
    pub fn reset_priority_to_active(&mut self) {
        self.priority_index = self.active_player_index;
        self.players_passed.clear();
    }

    /// CR 117.4: passes priority to the next living player in turn order.
    /// Returns true if every living player has now passed in succession.
    pub fn pass_priority_to_next(&mut self, player_id: &str) -> bool {
        self.players_passed.insert(player_id.to_string());

        let all_passed = self
            .living_turn_order
            .iter()
            .all(|id| self.players_passed.contains(id));

        if !all_passed {
            self.priority_index = (self.priority_index + 1) % self.living_turn_order.len();
        }

        all_passed
    }
}
