use crate::game::card::ObjectId;
use crate::game::event::GameEvent;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::zone::ZoneType;

use super::{
    AnswerContinuation, Continuation, DecisionKind, GameState, GameStatus, PendingDecision,
    ResolutionCompletion, ZoneMove,
};

pub(crate) const WRONG_DISCARD_COUNT: &str = "discard exactly the cards over the maximum hand size";
pub(crate) const DISCARD_NOT_IN_HAND: &str = "the chosen card is not in your hand";

const FIRST_TURN: u32 = 1;
/// CR 504.1
const DRAW_STEP_CARDS: u32 = 1;
const STARTING_PLAYER_INDEX: usize = 0;

impl GameState {
    /// CR 103.6: the time between the mulligans and the first turn. The
    /// engine has no step before the first turn, so the untap step of the
    /// first turn, which has nothing to untap, stands for it.
    pub fn is_before_first_turn(&self) -> bool {
        self.status == GameStatus::InProgress
            && self.turn_number == FIRST_TURN
            && self.phase == Phase::Beginning(BeginningStep::Untap)
    }

    /// CR 500: moves to the next step or phase, or to the next turn after the
    /// last step, and performs the turn-based actions of the new step.
    pub fn advance_phase(&mut self) {
        self.empty_mana_pools();
        // CR 511.3: creatures stop being attacking and blocking creatures
        // as the end of combat step ends.
        if self.phase == Phase::Combat(CombatStep::EndOfCombat) {
            self.combat = None;
        }
        if self.phase == Phase::Ending(EndingStep::Cleanup) {
            // CR 514.3a: the players had priority in this cleanup step, so
            // another cleanup step begins.
            self.begin_step();
        } else if let Some(next) = self.next_phase() {
            tracing::debug!(from = ?self.phase, to = ?next, "advancing phase");
            self.phase = self.step_after_skips(next);
            self.begin_step();
        } else {
            tracing::debug!(turn = self.turn_number, "advancing turn");
            self.advance_turn();
        }
        self.reset_priority_to_active();
    }

    /// CR 500.11: the step that begins in place of `next`.
    /// - CR 508.8: with no attackers, the declare blockers and combat damage
    ///   steps are skipped.
    /// - CR 510.4: there is a first strike damage step only if a combatant
    ///   has first strike or double strike.
    fn step_after_skips(&self, next: Phase) -> Phase {
        match next {
            Phase::Combat(CombatStep::DeclareBlockers) if self.combat_has_no_attackers() => {
                Phase::Combat(CombatStep::EndOfCombat)
            }
            Phase::Combat(CombatStep::FirstStrikeDamage)
                if !self.any_combatant_has_first_strike() =>
            {
                Phase::Combat(CombatStep::CombatDamage)
            }
            _ => next,
        }
    }

    /// CR 500.8: an additional combat phase starts directly after the
    /// combat phase in which an effect added it.
    fn next_phase(&mut self) -> Option<Phase> {
        let combat_ends = self.phase == Phase::Combat(CombatStep::EndOfCombat);
        if combat_ends && self.additional_combat_phases > 0 {
            self.additional_combat_phases -= 1;
            return Some(Phase::Combat(CombatStep::BeginningOfCombat));
        }
        self.phase.next()
    }

    /// CR 514.3a: the cleanup step ends, and with it the turn, when its check
    /// performed no state-based action and nothing waits to go on the stack
    /// or for a decision. Returns whether the turn ended.
    pub fn end_quiet_cleanup(&mut self, state_based_actions_performed: bool) -> bool {
        let quiet = self.phase == Phase::Ending(EndingStep::Cleanup)
            && !state_based_actions_performed
            && self.pending_triggers.is_empty()
            && self.pending_decision.is_none()
            && self.stack.is_empty();
        if quiet {
            self.empty_mana_pools();
            self.advance_turn();
        }
        quiet
    }

    /// CR 514.1: the active player discards the chosen cards to get down to
    /// the maximum hand size, then the cleanup step goes on. `Waiting`
    /// means a discard waits on a CR 616.1 choice that this asked for, and
    /// the cleanup step goes on once the choice is made.
    pub fn discard_to_hand_size(&mut self, cards: &[ObjectId]) -> Result<ZoneMove, &'static str> {
        let active_id = self.active_player().id.clone();
        if cards.len() != self.cards_over_hand_size(&active_id) {
            return Err(WRONG_DISCARD_COUNT);
        }
        if cards.iter().any(|card| !self.is_in_hand(&active_id, *card)) {
            return Err(DISCARD_NOT_IN_HAND);
        }
        self.pending_decision = None;
        let mut waiting = false;
        for card in cards {
            waiting |= self.send_to_graveyard(*card) == ZoneMove::Waiting;
        }
        let after_discard = || Continuation {
            completion: ResolutionCompletion::CleanupDiscard,
            ..Continuation::default()
        };
        if waiting && self.ask_zone_change_choice(after_discard) {
            return Ok(ZoneMove::Waiting);
        }
        self.end_turn_effects();
        Ok(ZoneMove::Moved)
    }

    fn cards_over_hand_size(&self, player_id: &str) -> usize {
        let Some(maximum) = self
            .get_player(player_id)
            .and_then(|player| player.maximum_hand_size)
        else {
            return 0;
        };
        let maximum = usize::try_from(maximum).unwrap_or(usize::MAX);
        self.player_zones
            .get(player_id)
            .map_or(0, |zones| zones.hand.len().saturating_sub(maximum))
    }

    fn begin_cleanup(&mut self) {
        let active_id = self.active_player().id.clone();
        let excess = self.cards_over_hand_size(&active_id);
        if excess == 0 {
            self.end_turn_effects();
            return;
        }
        let legal = self
            .player_zones
            .get(&active_id)
            .map(|zones| {
                zones
                    .hand
                    .iter()
                    .copied()
                    .map(SpellTarget::Object)
                    .collect()
            })
            .unwrap_or_default();
        let count = u32::try_from(excess).unwrap_or(u32::MAX);
        self.pending_decision = Some(PendingDecision {
            player_id: active_id,
            kind: DecisionKind::ChooseObjects {
                min: count,
                max: count,
                legal,
                reveal_hidden: true,
                allow_repeats: false,
            },
            prompt: format!("Discard {count} card(s) down to your maximum hand size"),
            continuation: Continuation::after(AnswerContinuation::CleanupDiscard),
        });
    }

    /// CR 514.2
    pub(crate) fn end_turn_effects(&mut self) {
        for id in &self.battlefield {
            if let Some(card) = self.objects.get_mut(id) {
                card.damage_marked = 0;
                card.damaged_by_deathtouch = false;
            }
        }
        let battlefield = self.battlefield.clone();
        self.return_unplayed_outside_cards();
        self.continuous_effects.cleanup_end_of_turn(&battlefield);
        let active_player = self.active_player().id.clone();
        self.continuous_effects
            .expire_until_end_of_next_turn(&active_player, self.turn_number);
        // CR 514.3: "this turn" facts end with the cleanup step.
        self.turn_trackers.reset_for_new_turn();
        self.lands_played_this_turn = 0;
    }

    fn on_phase_enter(&mut self) {
        let active_id = self.active_player().id.clone();
        match self.phase {
            // CR 502.3
            Phase::Beginning(BeginningStep::Untap) => {
                tracing::debug!("untapping permanents");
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
                    if !exerted.contains(&id) && !self.kept_from_untapping(id) {
                        self.untap_permanent(id);
                    }
                    if let Some(card) = self.objects.get_mut(&id) {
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
                    self.draw_cards(&active_id, DRAW_STEP_CARDS);
                }
            }
            // CR 510.2
            Phase::Combat(CombatStep::FirstStrikeDamage)
            | Phase::Combat(CombatStep::CombatDamage) => {
                self.deal_combat_damage();
            }
            // CR 714.3b
            Phase::PrecombatMain => self.add_precombat_lore_counters(),
            // CR 514.1, 514.2
            Phase::Ending(EndingStep::Cleanup) => self.begin_cleanup(),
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

    /// CR 723.1a, 723.1b: the first steps of an effect that ends the turn.
    /// - 723.1a: abilities that triggered and wait to go on the stack are
    ///   gone.
    /// - 723.1b: every spell and ability on the stack is exiled.
    ///
    /// CR 723.1c: the caller checks state-based actions next, and then calls
    /// `skip_to_cleanup`.
    pub fn exile_stack_to_end_turn(&mut self) {
        self.pending_triggers.clear();
        let entries: Vec<StackEntry> = self.stack.entries().to_vec();
        for entry in entries {
            match entry.kind {
                StackEntryKind::Spell { object_id } => {
                    self.move_object(object_id, ZoneType::Exile);
                }
                StackEntryKind::Ability { .. } => {
                    self.stack.remove_ability(entry.id);
                }
            }
        }
    }

    /// CR 723.1d: creatures leave combat, and the game skips to the cleanup
    /// step.
    /// CR 723.1f: an ability that triggers during these steps goes on the
    /// stack in the cleanup step.
    pub fn skip_to_cleanup(&mut self) {
        self.combat = None;
        self.empty_mana_pools();
        self.phase = Phase::Ending(EndingStep::Cleanup);
        self.begin_step();
        self.reset_priority_to_active();
    }

    pub fn advance_turn(&mut self) {
        self.active_player_index = (self.active_player_index + 1) % self.living_turn_order.len();
        self.turn_number += 1;
        self.phase = Phase::Beginning(BeginningStep::Untap);
        self.continuous_effects
            .expire_until_next_turn(&self.active_player().id.clone());
        self.lands_played_this_turn = 0;
        self.additional_combat_phases = 0;
        // CR 514.3: "this turn" facts belong to the turn that just ended.
        self.turn_trackers.reset_for_new_turn();
        self.begin_step();
        // CR 502.4: no player receives priority during the untap step, so
        // the upkeep begins as soon as the permanents untap.
        self.phase = Phase::Beginning(BeginningStep::Upkeep);
        self.begin_step();
        self.reset_priority_to_active();
    }
}

#[cfg(test)]
mod tests_cleanup_discard;
#[cfg(test)]
mod tests_end_of_combat;
