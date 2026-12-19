use super::tests_control_support::is_tapped;
use super::tests_support::{answer, game, in_hand, life, ALICE};
use crate::engine::actions::play_land;
use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, GameState};

const STARTING_LIFE: i32 = 20;
const SHOCK_LIFE: i32 = 2;
const LAND_TYPES: [&str; 2] = ["Swamp", "Forest"];

fn play_overgrown_tomb(state: &mut GameState, pays: bool) -> ObjectId {
    let land = in_hand(state, ALICE, "Overgrown Tomb");
    play_land(state, ALICE, land).unwrap();
    answer(state, ALICE, DecisionAnswer::YesNo(pays));
    land
}

#[test]
fn overgrown_tomb_enters_untapped_for_two_life_or_tapped() {
    for pays in [true, false] {
        let mut state = game();
        let land = play_overgrown_tomb(&mut state, pays);
        assert_eq!(is_tapped(&state, land), !pays);
        let paid_life = if pays { SHOCK_LIFE } else { 0 };
        assert_eq!(life(&state, ALICE), STARTING_LIFE - paid_life);
    }
}

// CR 305.6: the basic land types give the mana abilities.
#[test]
fn overgrown_tomb_is_a_swamp_forest() {
    let mut state = game();
    let land = play_overgrown_tomb(&mut state, true);
    let card = state.effective_card(land).unwrap();
    for subtype in LAND_TYPES {
        assert!(
            card.subtypes.iter().any(|listed| listed == subtype),
            "{subtype}"
        );
    }
}
