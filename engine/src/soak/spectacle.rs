use crate::engine::legal_actions::LegalAction;
use crate::game::card::ObjectId;
use crate::game::casting::{AlternativeCostKind, CastWay};
use crate::game::mana::ManaCost;
use crate::game::state::GameState;

/// CR 702.137a: the spectacle way of the card and its total cost, when
/// the engine lists it. The bot pays it whenever it can, since a
/// spectacle cost is lower than the mana cost.
pub(super) fn spectacle_cast(
    state: &GameState,
    actions: &[LegalAction],
    spell: ObjectId,
) -> Option<(CastWay, ManaCost)> {
    let mana_cost = actions.iter().find_map(|action| match action {
        LegalAction::CastSpell {
            object_id,
            alternative_costs,
            ..
        } if *object_id == spell => alternative_costs
            .iter()
            .find(|cost| cost.kind == AlternativeCostKind::Spectacle)
            .map(|cost| cost.mana_cost.clone()),
        _ => None,
    })?;
    let index = state
        .objects
        .get(&spell)?
        .definition
        .casting
        .alternative_costs
        .iter()
        .position(|cost| cost.kind == AlternativeCostKind::Spectacle)?;
    Some((CastWay::Alternative(index), mana_cost))
}
