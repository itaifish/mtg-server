use serde::{Deserialize, Serialize};

use crate::engine::actions::combat::must_declare_attackers;
use crate::engine::actions::{self, combat, pregame, ActionError, SacrificeChoice};
use crate::engine::triggers::is_target_decision;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::SymbolPayment;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AttackerInfo, AutoPassMode, BlockerInfo, DecisionAnswer, GameState, Timestamp,
};

/// One player action with every argument the engine needs, so that applying
/// the same actions to the same state gives the same game.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameAction {
    PassPriority,
    PlayLand {
        object_id: ObjectId,
    },
    CastSpell {
        request: Box<CastRequest>,
        hold_priority: bool,
    },
    ActivateManaAbility {
        object_id: ObjectId,
        ability_index: usize,
        #[serde(default)]
        chosen_permanent: Option<ObjectId>,
        #[serde(default)]
        paying_for: Option<ObjectId>,
    },
    ActivateAbility {
        object_id: ObjectId,
        ability_index: usize,
        targets: Vec<SpellTarget>,
        payment: Vec<SymbolPayment>,
        hold_priority: bool,
    },
    DeclareAttackers {
        attackers: Vec<AttackerInfo>,
    },
    DeclareBlockers {
        blockers: Vec<BlockerInfo>,
    },
    ChooseFirstPlayer {
        first_player_id: String,
    },
    Mulligan,
    RevealOpeningHand {
        object_id: ObjectId,
    },
    KeepHand {
        cards_to_bottom: Vec<ObjectId>,
    },
    Concede,
    SetAutoPass {
        mode: AutoPassMode,
    },
    MakeChoice {
        answer: DecisionAnswer,
    },
    /// The server takes this action for a player whose time bank is empty.
    /// No client can submit it.
    LoseOnTime,
}

impl GameAction {
    /// Runs the action for `player_id` through the engine. Every action
    /// the engine accepts advances `action_count`, so a client that reads
    /// the game with the count it knows gets the new state. An activation
    /// that stops to ask which permanent pays a cost is one such action.
    pub fn apply(&self, state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
        let action_count = state.action_count;
        self.run(state, player_id)?;
        if state.action_count == action_count {
            state.record_action();
        }
        Ok(())
    }

    fn run(&self, state: &mut GameState, player_id: &str) -> Result<(), ActionError> {
        match self {
            Self::PassPriority => actions::pass_priority(state, player_id),
            Self::PlayLand { object_id } => actions::play_land(state, player_id, *object_id),
            Self::CastSpell {
                request,
                hold_priority,
            } => {
                actions::cast_spell_with(state, player_id, request.as_ref().clone())?;
                // CR 117.3c: the caster gets priority back. Most players pass
                // it at once, so the server does that unless the client asks to
                // hold.
                pass_unless_held(state, player_id, *hold_priority)
            }
            Self::ActivateManaAbility {
                object_id,
                ability_index,
                chosen_permanent,
                paying_for,
            } => actions::activate_mana_ability_with_choice(
                state,
                player_id,
                *object_id,
                *ability_index,
                SacrificeChoice {
                    chosen_permanent: *chosen_permanent,
                    paying_for: *paying_for,
                },
            ),
            Self::ActivateAbility {
                object_id,
                ability_index,
                targets,
                payment,
                hold_priority,
            } => {
                actions::activate_ability(
                    state,
                    player_id,
                    *object_id,
                    *ability_index,
                    targets.clone(),
                    payment,
                )?;
                pass_unless_held(state, player_id, *hold_priority)
            }
            Self::DeclareAttackers { attackers } => {
                combat::declare_attackers(state, player_id, attackers.clone())
            }
            Self::DeclareBlockers { blockers } => {
                combat::declare_blockers(state, player_id, blockers.clone())
            }
            Self::ChooseFirstPlayer { first_player_id } => {
                pregame::choose_first_player(state, player_id, first_player_id)
            }
            Self::Mulligan => pregame::mulligan(state, player_id),
            Self::RevealOpeningHand { object_id } => {
                pregame::reveal_opening_hand_card(state, player_id, *object_id)
            }
            Self::KeepHand { cards_to_bottom } => {
                pregame::keep_hand(state, player_id, cards_to_bottom)
            }
            Self::Concede => actions::concede(state, player_id),
            Self::SetAutoPass { mode } => actions::set_auto_pass(state, player_id, mode.clone()),
            Self::MakeChoice { answer } => match answer {
                DecisionAnswer::Objects(targets)
                    if state
                        .pending_decision
                        .as_ref()
                        .is_some_and(is_target_decision) =>
                {
                    actions::choose_trigger_targets(state, player_id, targets.clone())
                }
                answer => actions::resolve_choice(state, player_id, answer.clone()),
            },
            // CR 104.3a: a player who concedes loses at once. Running out of
            // time is treated as that player conceding.
            Self::LoseOnTime => {
                state.record_time_out(player_id);
                actions::concede(state, player_id)
            }
        }
    }
}

/// Passes priority after a cast or an activation, unless the client asked
/// to hold it. The player also keeps priority when:
///
/// - a choice of that player is still open, so the action is not finished;
/// - the stack is empty, as after a special action (CR 116.3) or an ability
///   that only made mana, because the pass could end the step;
/// - a creature of that player must attack and no attackers are declared
///   (CR 508.1d), because the pass would declare none and be refused. The
///   engine allows no cast or activation in that state now
///   (`DECLARATIONS_FIRST`), so this protects the pass alone.
pub(super) fn pass_unless_held(
    state: &mut GameState,
    player_id: &str,
    hold_priority: bool,
) -> Result<(), ActionError> {
    let passes = !hold_priority
        && state.pending_decision.is_none()
        && state.has_priority(player_id)
        && !state.stack.is_empty()
        && !must_declare_attackers(state, player_id);
    if passes {
        actions::pass_priority(state, player_id)?;
    }
    Ok(())
}

/// An action and the time the server took it. Both share one JSON object,
/// so the log keeps them in its one action column.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimedAction {
    #[serde(flatten)]
    pub action: GameAction,
    /// Absent in logs written before games had clocks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub now: Option<Timestamp>,
}

/// An action, the player who took it and when, as the action log stores it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoggedAction {
    pub player_id: String,
    pub action: TimedAction,
}

impl LoggedAction {
    /// An action with no time, which leaves the clock as it is.
    #[cfg(any(test, feature = "soak"))]
    pub fn new(player_id: impl Into<String>, action: GameAction) -> Self {
        Self {
            player_id: player_id.into(),
            action: TimedAction { action, now: None },
        }
    }

    pub fn at(player_id: impl Into<String>, action: GameAction, now: Timestamp) -> Self {
        Self {
            player_id: player_id.into(),
            action: TimedAction {
                action,
                now: Some(now),
            },
        }
    }

    /// Charges the clock up to the time of the action, then runs the action.
    /// The request handler and the replay both apply actions through here,
    /// so they charge the same time.
    pub fn apply(&self, state: &mut GameState) -> Result<(), ActionError> {
        let TimedAction { action, now } = &self.action;
        if let Some(now) = *now {
            state.charge_clock(now);
        }
        action.apply(state, &self.player_id)?;
        if let Some(now) = *now {
            state.charge_clock(now);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests_mana_ability_serde;
