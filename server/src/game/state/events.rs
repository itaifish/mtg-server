use crate::game::event::{collect_triggers, GameEvent};

use super::GameState;

impl GameState {
    /// CR 603.2: every triggered ability that matches `event` triggers. The
    /// abilities wait in `pending_triggers` until a player would receive
    /// priority.
    pub fn emit_event(&mut self, event: &GameEvent) {
        if self.defer_entry_event(event) {
            return;
        }
        self.log_event(event);

        let collected = collect_triggers(self, event);
        self.continuous_effects
            .remove_delayed_triggers(&collected.delayed);
        self.continuous_effects.record_step_triggers(
            self.turn_number,
            self.phase,
            collected.once_per_step,
        );
        self.batch_triggers
            .retain(|_, action| *action == self.action_count);
        for key in collected.batch {
            self.batch_triggers.insert(key, self.action_count);
        }
        self.turn_trackers
            .once_per_turn_triggers
            .extend(collected.once_per_turn);
        self.pending_triggers.extend(collected.triggers);
    }
}
