use mtg_engine::engine::actions::cast::WAY_NOT_AVAILABLE;
use mtg_engine::engine::actions::legality::illegal;
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::{AlternativeCostKind, CastWay, CastZone};
use mtg_engine::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{
    AttackTarget, AttackerInfo, AutoPassMode, BlockerInfo, DecisionAnswer, GameState, PassStop,
    PassUntil,
};
use mtg_server_sdk::model as api;

use crate::conversions::{Convert, ConvertInto, TryConvert, TryConvertInto};

/// The alternative cost that each way of the API names.
pub(crate) const ALTERNATIVE_WAYS: [(api::CastWayEnum, AlternativeCostKind); 10] = [
    (api::CastWayEnum::Dash, AlternativeCostKind::Dash),
    (api::CastWayEnum::Escape, AlternativeCostKind::Escape),
    (api::CastWayEnum::Evoke, AlternativeCostKind::Evoke),
    (api::CastWayEnum::Warp, AlternativeCostKind::Warp),
    (api::CastWayEnum::Sacrifice, AlternativeCostKind::Sacrifice),
    (api::CastWayEnum::Bestow, AlternativeCostKind::Bestow),
    (api::CastWayEnum::Flashback, AlternativeCostKind::Flashback),
    (api::CastWayEnum::Impending, AlternativeCostKind::Impending),
    (api::CastWayEnum::Pitch, AlternativeCostKind::Pitch),
    (api::CastWayEnum::Spectacle, AlternativeCostKind::Spectacle),
];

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

impl TryConvert<&api::AttackerEntry> for AttackerInfo {
    type Error = ActionError;

    fn try_convert(entry: &api::AttackerEntry) -> Result<Self, Self::Error> {
        Ok(Self {
            object_id: object_id(entry.object_id)?,
            target: match entry.target_planeswalker_id {
                Some(planeswalker) => AttackTarget::Planeswalker(object_id(planeswalker)?),
                None => AttackTarget::Player(entry.target_player_id.clone()),
            },
        })
    }
}

impl TryConvert<&api::BlockerEntry> for BlockerInfo {
    type Error = ActionError;

    fn try_convert(entry: &api::BlockerEntry) -> Result<Self, Self::Error> {
        Ok(Self {
            object_id: object_id(entry.object_id)?,
            blocking: object_id(entry.blocking_id)?,
            removed: false,
        })
    }
}

impl TryConvert<&api::SpellTarget> for SpellTarget {
    type Error = ActionError;

    fn try_convert(target: &api::SpellTarget) -> Result<Self, Self::Error> {
        Ok(match target {
            api::SpellTarget::Player(player) => Self::Player(player.player_id.clone()),
            api::SpellTarget::Object(object) => Self::Object(object_id(object.object_id)?),
        })
    }
}

/// CR 601.2b: the way of the card that `way` names. A card can have two
/// costs of one kind, such as bestow from the hand and bestow from the
/// graveyard, so the cost for the zone the card is in comes first. A card
/// with flashback from an effect and none printed is cast with flashback
/// for its mana cost. A card with no cost of that kind is refused here,
/// and a way the card can't be cast now is refused by the cast.
pub fn cast_way(
    state: &GameState,
    object_id: ObjectId,
    way: &api::CastWayEnum,
) -> Result<CastWay, ActionError> {
    if *way == api::CastWayEnum::Normal {
        return Ok(CastWay::Normal);
    }
    let kind = ALTERNATIVE_WAYS
        .iter()
        .find(|(named, _)| named == way)
        .map(|(_, kind)| *kind)
        .ok_or_else(|| illegal(WAY_NOT_AVAILABLE))?;
    let card = state.objects.get(&object_id);
    let costs = card
        .map(|card| card.definition.casting.alternative_costs.as_slice())
        .unwrap_or_default();
    let zone = state.find_zone(object_id).map(|(zone, _)| zone);
    let of_kind: Vec<usize> = (0..costs.len())
        .filter(|index| costs[*index].kind == kind)
        .collect();
    // CR 702.34a: flashback granted by an effect, such as Past in Flames,
    // casts the card for its mana cost. Such an effect grants flashback to
    // cards in the graveyard of its controller, who owns them.
    let granted_flashback = kind == AlternativeCostKind::Flashback
        && of_kind.is_empty()
        && card.is_some_and(|card| state.has_granted_flashback(&card.owner, object_id));
    if granted_flashback {
        return Ok(CastWay::Normal);
    }
    of_kind
        .iter()
        .find(|index| zone.is_some_and(|zone| costs[**index].cast_from == CastZone::Only(zone)))
        .or_else(|| of_kind.first())
        .copied()
        .map(CastWay::Alternative)
        .ok_or_else(|| illegal(WAY_NOT_AVAILABLE))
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

impl TryConvert<&api::MakeChoiceAction> for DecisionAnswer {
    type Error = ActionError;

    fn try_convert(action: &api::MakeChoiceAction) -> Result<Self, Self::Error> {
        Ok(match action {
            api::MakeChoiceAction::YesNo(answer) => Self::YesNo(answer.value),
            api::MakeChoiceAction::ChooseObjects(answer) => Self::Objects(
                answer
                    .targets
                    .iter()
                    .map(TryConvertInto::try_convert_into)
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

impl Convert<api::GamePhase> for Phase {
    fn convert(phase: api::GamePhase) -> Self {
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
pub fn auto_pass_mode(action: &api::SetAutoPassAction, state: &GameState) -> AutoPassMode {
    let until = |stop| AutoPassMode::Until(PassUntil::new(stop, state));
    match action.mode {
        api::AutoPassModeEnum::None => AutoPassMode::None,
        api::AutoPassModeEnum::UntilStackOrTurn => AutoPassMode::UntilStackOrTurn {
            set_on_turn: state.turn_number,
        },
        api::AutoPassModeEnum::UntilPhase => AutoPassMode::UntilPhase(
            action
                .stop_at_phase
                .clone()
                .map_or(Phase::PrecombatMain, ConvertInto::convert_into),
        ),
        api::AutoPassModeEnum::UntilStackEmpty => until(PassStop::StackEmpty),
        api::AutoPassModeEnum::UntilEndOfTurn => until(PassStop::EndOfTurn),
        api::AutoPassModeEnum::UntilMyNextTurn => until(PassStop::NextTurn),
    }
}

impl Convert<&AutoPassMode> for api::AutoPassModeEnum {
    fn convert(mode: &AutoPassMode) -> Self {
        match mode {
            AutoPassMode::None => Self::None,
            AutoPassMode::UntilPhase(_) => Self::UntilPhase,
            AutoPassMode::UntilStackOrTurn { .. } => Self::UntilStackOrTurn,
            AutoPassMode::Until(pass) => match pass.stop {
                PassStop::StackEmpty => Self::UntilStackEmpty,
                PassStop::EndOfTurn => Self::UntilEndOfTurn,
                PassStop::NextTurn => Self::UntilMyNextTurn,
            },
        }
    }
}

#[cfg(test)]
#[path = "tests_cast_way_flashback.rs"]
mod tests_cast_way_flashback;
#[cfg(test)]
#[path = "tests_cast_way_spectacle.rs"]
mod tests_cast_way_spectacle;
