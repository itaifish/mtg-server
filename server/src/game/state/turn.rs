use crate::game::card::ObjectId;
use crate::game::event::GameEvent;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};

use super::GameState;

const FIRST_TURN: u32 = 1;
const STARTING_PLAYER_INDEX: usize = 0;

impl GameState {
    /// CR 500: moves to the next step or phase, or to the next turn after the
    /// last step, and performs the turn-based actions of the new step.
    pub fn advance_phase(&mut self) {
        self.empty_mana_pools();
        if let Some(next) = self.phase.next() {
            tracing::info!(
                "Advancing phase from {:#?} to {:#?}",
                self.phase,
                self.phase.next()
            );
            // CR 510.4: there is a first strike damage step only if a
            // combatant has first strike or double strike.
            self.phase = if next == Phase::Combat(CombatStep::FirstStrikeDamage)
                && !self.any_combatant_has_first_strike()
            {
                Phase::Combat(CombatStep::CombatDamage)
            } else {
                next
            };
            self.begin_step();
        } else {
            tracing::info!("Advancing turn");
            self.advance_turn();
        }
        self.reset_priority_to_active();

        // CR 514.3: no player receives priority during the cleanup step
        // unless a triggered ability waits to go on the stack.
        if matches!(self.phase, Phase::Ending(EndingStep::Cleanup))
            && self.pending_triggers.is_empty()
        {
            self.advance_phase();
        }
    }

    fn on_phase_enter(&mut self) {
        let active_id = self.active_player().id.clone();
        match self.phase {
            // CR 502.3
            Phase::Beginning(BeginningStep::Untap) => {
                tracing::info!("Untapping permanents");
                // CR 701.43a
                let exerted = self.take_exerted(&active_id);
                let to_untap: Vec<ObjectId> = self
                    .battlefield
                    .iter()
                    .filter(|id| {
                        self.objects
                            .get(id)
                            .map(|c| *c.controller() == active_id)
                            .unwrap_or(false)
                    })
                    .copied()
                    .collect();
                for id in to_untap {
                    if let Some(card) = self.objects.get_mut(&id) {
                        if !exerted.contains(&id) {
                            card.tapped = false;
                        }
                        card.summoning_sick = false;
                    }
                }
            }
            // CR 504.1
            // CR 103.8a: the player who goes first skips the draw step of
            // their first turn.
            Phase::Beginning(BeginningStep::Draw) => {
                let skip = self.turn_number == FIRST_TURN
                    && self.active_player_index == STARTING_PLAYER_INDEX;
                if !skip {
                    self.draw_card(&active_id);
                }
            }
            // CR 510.2
            Phase::Combat(CombatStep::FirstStrikeDamage)
            | Phase::Combat(CombatStep::CombatDamage) => {
                self.deal_combat_damage();
            }
            // CR 511.3
            Phase::Combat(CombatStep::EndOfCombat) => {
                self.combat = None;
            }
            // CR 514.2
            Phase::Ending(EndingStep::Cleanup) => {
                for id in &self.battlefield {
                    if let Some(card) = self.objects.get_mut(id) {
                        card.damage_marked = 0;
                        card.damaged_by_deathtouch = false;
                    }
                }
                // CR 514.2
                let battlefield = self.battlefield.clone();
                self.continuous_effects.cleanup_end_of_turn(&battlefield);
                // CR 514.3: "this turn" facts end with the cleanup step.
                self.turn_trackers.reset_for_new_turn();
                self.lands_played_this_turn = 0;
            }
            _ => {}
        }
    }

    fn begin_step(&mut self) {
        self.turn_trackers.start_step();
        let active_player = self.active_player().id.clone();
        let first_upkeep = self.phase == Phase::Beginning(BeginningStep::Upkeep)
            && !self.first_upkeeps_started.contains(&active_player);
        self.emit_event(&GameEvent::PhaseStarted {
            phase: self.phase,
            active_player: active_player.clone(),
        });
        if first_upkeep {
            self.first_upkeeps_started.insert(active_player);
        }
        self.on_phase_enter();
    }

    pub fn advance_turn(&mut self) {
        self.active_player_index = (self.active_player_index + 1) % self.living_turn_order.len();
        self.turn_number += 1;
        self.phase = Phase::Beginning(BeginningStep::Untap);
        self.continuous_effects
            .expire_until_next_turn(&self.active_player().id.clone());
        self.lands_played_this_turn = 0;
        // CR 514.3: "this turn" facts belong to the turn that just ended.
        self.turn_trackers.reset_for_new_turn();
        self.begin_step();
        self.reset_priority_to_active();
    }
}
