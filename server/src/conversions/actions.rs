use mtg_server_sdk::model as api;

use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{AttackTarget, AttackerInfo, AutoPassMode, BlockerInfo, DecisionAnswer};

/// The API carries object ids as signed 64-bit numbers. A negative one names
/// no object, and a plain cast would turn it into a huge valid-looking id.
pub fn object_id(raw: i64) -> Result<ObjectId, ActionError> {
    ObjectId::try_from(raw)
        .map_err(|_| ActionError::Illegal(format!("object id {raw} must not be negative")))
}

pub fn object_ids(raw: &[i64]) -> Result<Vec<ObjectId>, ActionError> {
    raw.iter().copied().map(object_id).collect()
}

pub fn ability_index(raw: i32) -> Result<usize, ActionError> {
    usize::try_from(raw)
        .map_err(|_| ActionError::Illegal(format!("ability index {raw} must not be negative")))
}

impl TryFrom<&api::AttackerEntry> for AttackerInfo {
    type Error = ActionError;

    fn try_from(entry: &api::AttackerEntry) -> Result<Self, Self::Error> {
        Ok(Self {
            object_id: object_id(entry.object_id)?,
            target: match entry.target_planeswalker_id {
                Some(planeswalker) => AttackTarget::Planeswalker(object_id(planeswalker)?),
                None => AttackTarget::Player(entry.target_player_id.clone()),
            },
        })
    }
}

impl TryFrom<&api::BlockerEntry> for BlockerInfo {
    type Error = ActionError;

    fn try_from(entry: &api::BlockerEntry) -> Result<Self, Self::Error> {
        Ok(Self {
            object_id: object_id(entry.object_id)?,
            blocking: object_id(entry.blocking_id)?,
            removed: false,
        })
    }
}

impl TryFrom<&api::SpellTarget> for SpellTarget {
    type Error = ActionError;

    fn try_from(target: &api::SpellTarget) -> Result<Self, Self::Error> {
        Ok(match target {
            api::SpellTarget::Player(player) => Self::Player(player.player_id.clone()),
            api::SpellTarget::Object(object) => Self::Object(object_id(object.object_id)?),
        })
    }
}

pub fn mode_index(raw: i32) -> Result<u32, ActionError> {
    non_negative(raw, "mode index")
}

pub fn announced_x(raw: i32) -> Result<u32, ActionError> {
    non_negative(raw, "X")
}

fn non_negative(raw: i32, what: &str) -> Result<u32, ActionError> {
    u32::try_from(raw)
        .map_err(|_| ActionError::Illegal(format!("{what} {raw} must not be negative")))
}

impl TryFrom<&api::MakeChoiceAction> for DecisionAnswer {
    type Error = ActionError;

    fn try_from(action: &api::MakeChoiceAction) -> Result<Self, Self::Error> {
        Ok(match action {
            api::MakeChoiceAction::YesNo(answer) => Self::YesNo(answer.value),
            api::MakeChoiceAction::ChooseObjects(answer) => Self::Objects(
                answer
                    .targets
                    .iter()
                    .map(TryInto::try_into)
                    .collect::<Result<_, _>>()?,
            ),
            api::MakeChoiceAction::ChooseNumber(answer) => {
                Self::Number(non_negative(answer.value, "chosen number")?)
            }
            api::MakeChoiceAction::ChooseMode(answer) => Self::Modes(
                answer
                    .indices
                    .iter()
                    .copied()
                    .map(mode_index)
                    .collect::<Result<_, _>>()?,
            ),
            api::MakeChoiceAction::OrderObjects(answer) => {
                Self::Order(object_ids(&answer.object_ids)?)
            }
        })
    }
}

impl From<api::GamePhase> for Phase {
    fn from(phase: api::GamePhase) -> Self {
        match phase {
            api::GamePhase::Untap => Self::Beginning(BeginningStep::Untap),
            api::GamePhase::Upkeep => Self::Beginning(BeginningStep::Upkeep),
            api::GamePhase::Draw => Self::Beginning(BeginningStep::Draw),
            api::GamePhase::PrecombatMain => Self::PrecombatMain,
            api::GamePhase::BeginningOfCombat => Self::Combat(CombatStep::BeginningOfCombat),
            api::GamePhase::DeclareAttackers => Self::Combat(CombatStep::DeclareAttackers),
            api::GamePhase::DeclareBlockers => Self::Combat(CombatStep::DeclareBlockers),
            api::GamePhase::FirstStrikeDamage => Self::Combat(CombatStep::FirstStrikeDamage),
            api::GamePhase::CombatDamage => Self::Combat(CombatStep::CombatDamage),
            api::GamePhase::EndOfCombat => Self::Combat(CombatStep::EndOfCombat),
            api::GamePhase::PostcombatMain => Self::PostcombatMain,
            api::GamePhase::EndStep => Self::Ending(EndingStep::End),
            api::GamePhase::Cleanup => Self::Ending(EndingStep::Cleanup),
        }
    }
}

/// `UNTIL_PHASE` without a phase stops at the next precombat main phase.
pub fn auto_pass_mode(action: &api::SetAutoPassAction, current_turn: u32) -> AutoPassMode {
    match action.mode {
        api::AutoPassModeEnum::None => AutoPassMode::None,
        api::AutoPassModeEnum::UntilStackOrTurn => AutoPassMode::UntilStackOrTurn {
            set_on_turn: current_turn,
        },
        api::AutoPassModeEnum::UntilPhase => AutoPassMode::UntilPhase(
            action
                .stop_at_phase
                .clone()
                .map_or(Phase::PrecombatMain, Into::into),
        ),
    }
}
