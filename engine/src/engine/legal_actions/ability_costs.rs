use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::state::GameState;

use super::super::actions::ability_cost::can_pay_costs;

/// CR 602.2b, 605.3a: whether the costs of an ability other than its mana
/// can be paid now. The player activates mana abilities to pay a mana cost
/// as the ability is activated, so the mana pool does not decide whether
/// the ability is listed. Spells are listed the same way.
pub(super) fn can_pay_besides_mana(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    costs: &[AbilityCost],
) -> bool {
    let other_costs: Vec<AbilityCost> = costs
        .iter()
        .filter(|cost| !matches!(cost, AbilityCost::Mana(_)))
        .cloned()
        .collect();
    can_pay_costs(state, player_id, object_id, &other_costs).is_ok()
}
