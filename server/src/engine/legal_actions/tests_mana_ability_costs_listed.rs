use super::{for_player, LegalAction};
use crate::cards::tokens;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::game::ability::AbilityCost;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::state::GameState;

const GOOSE: &str = "Gilded Goose";
/// White, blue, black, red and green.
const COLORS: usize = 5;

// CR 605.4a: a triggered mana ability resolves at once. The engine holds
// every trigger made during a mana ability until that player's next action
// that is not a mana ability, so such a trigger would wait too. No card in
// the pool has one.

fn mana_ability_costs(state: &GameState, source: ObjectId) -> Vec<Vec<AbilityCost>> {
    for_player(state, ALICE)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id, costs, ..
            } if object_id == source => Some(costs),
            _ => None,
        })
        .collect()
}

// A client reads the costs to tell that the source spends another permanent.
#[test]
fn a_listed_mana_ability_carries_its_costs() {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));
    on_battlefield(&mut state, ALICE, CardDefinition::from(tokens::food()));

    let listed = mana_ability_costs(&state, goose);

    assert_eq!(listed.len(), COLORS);
    for costs in listed {
        assert!(costs.contains(&AbilityCost::TapSelf));
        assert!(costs
            .iter()
            .any(|cost| matches!(cost, AbilityCost::Sacrifice { count: 1, .. })));
    }
}

#[test]
fn a_mana_ability_that_sacrifices_a_food_is_not_listed_with_no_food() {
    let mut state = main_phase_game();
    let goose = on_battlefield(&mut state, ALICE, registered(GOOSE));

    assert!(mana_ability_costs(&state, goose).is_empty());
}
