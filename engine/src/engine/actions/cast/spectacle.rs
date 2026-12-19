use crate::game::card::CardDefinition;
use crate::game::casting::{
    AlternativeCostKind, CastRequest, CastWay, CastingRules, SpectacleRule,
};
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::Value;

use super::cost::generic_mana;

/// Skewer the Critics, the one card that earlier builds cast with the
/// reduction, has no {X} in its mana cost or its spectacle cost.
const NO_X: u32 = 0;

fn is_spectacle(rules: &CastingRules, way: CastWay) -> bool {
    let CastWay::Alternative(index) = way else {
        return false;
    };
    rules
        .alternative_costs
        .get(index)
        .is_some_and(|cost| cost.kind == AlternativeCostKind::Spectacle)
}

/// CR 702.137a: the ways of the cast. A request stored when spectacle was
/// a cost reduction has no spectacle way.
pub(super) fn ways_as_requested(
    request: &CastRequest,
    rules: &CastingRules,
    mut ways: Vec<CastWay>,
) -> Vec<CastWay> {
    if request.spectacle == SpectacleRule::CostReduction {
        ways.retain(|way| !is_spectacle(rules, *way));
    }
    ways
}

/// The card as the request casts it. For a request stored when spectacle
/// was a cost reduction, the mana cost is lower by the generic mana the
/// spectacle cost saves, for each opponent who lost life this turn. A
/// stored action log then replays to the game it recorded.
pub(super) fn definition_as_requested(request: &CastRequest, definition: &mut CardDefinition) {
    if request.spectacle != SpectacleRule::CostReduction
        || definition.casting.generic_reduction.is_some()
    {
        return;
    }
    let spectacle = definition
        .casting
        .alternative_costs
        .iter()
        .find(|cost| cost.kind == AlternativeCostKind::Spectacle);
    let (Some(spectacle), Some(mana_cost)) = (spectacle, &definition.mana_cost) else {
        return;
    };
    let saving = generic_mana(mana_cost, NO_X).saturating_sub(generic_mana(&spectacle.mana, NO_X));
    definition.casting.generic_reduction = Some(Value::Extended(ExtendedValue::Times {
        factor: saving,
        value: Box::new(Value::Extended(ExtendedValue::OpponentsWhoLostLifeThisTurn)),
    }));
}
