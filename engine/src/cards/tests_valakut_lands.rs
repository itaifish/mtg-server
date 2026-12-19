use super::tests_affinity_support::paid;
use super::tests_ponza_support::is_tapped;
use super::tests_support::{
    add_mana, game, hand, in_hand, in_library, life, permanent, player, resolve, ALICE, BOB,
};
use super::tests_valakut_support::{
    resolve_saying_yes, target_if_asked, DRYAD, FOREST, MOUNTAIN, STARTING_LIFE, VALAKUT,
    VALAKUT_DAMAGE,
};
use crate::engine::actions::{activate_ability, play_land};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const THICKET: &str = "Sheltered Thicket";
const CYCLING: usize = 0;
const CYCLING_MANA: u32 = 2;

fn valakut_with_mountains(mountains: usize) -> GameState {
    let mut state = game();
    permanent(&mut state, ALICE, VALAKUT);
    for _ in 0..mountains {
        permanent(&mut state, ALICE, MOUNTAIN);
    }
    state
}

// CR 603.4: five other Mountains make the trigger, and the controller may
// deal the damage.
#[test]
fn valakut_deals_three_damage_when_a_mountain_enters_beside_five_others() {
    let mut state = valakut_with_mountains(5);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);

    play_land(&mut state, ALICE, mountain).unwrap();
    target_if_asked(&mut state, player(BOB));
    resolve_saying_yes(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - VALAKUT_DAMAGE);
}

#[test]
fn valakut_does_not_trigger_with_four_other_mountains() {
    let mut state = valakut_with_mountains(4);
    let mountain = in_hand(&mut state, ALICE, MOUNTAIN);

    play_land(&mut state, ALICE, mountain).unwrap();

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
}

#[test]
fn valakut_does_not_trigger_on_a_land_that_is_not_a_mountain() {
    let mut state = valakut_with_mountains(5);
    let forest = in_hand(&mut state, ALICE, FOREST);

    play_land(&mut state, ALICE, forest).unwrap();

    assert!(state.stack.is_empty());
}

// CR 305.6: with Dryad of the Ilysian Grove every land Alice controls is a
// Mountain, the Forests included.
#[test]
fn valakut_counts_forests_as_mountains_beside_dryad_of_the_ilysian_grove() {
    let mut state = game();
    permanent(&mut state, ALICE, VALAKUT);
    permanent(&mut state, ALICE, DRYAD);
    for _ in 0..5 {
        permanent(&mut state, ALICE, FOREST);
    }
    let forest = in_hand(&mut state, ALICE, FOREST);

    play_land(&mut state, ALICE, forest).unwrap();
    target_if_asked(&mut state, player(BOB));
    resolve_saying_yes(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - VALAKUT_DAMAGE);
}

#[test]
fn valakut_enters_tapped() {
    let mut state = game();
    let valakut = in_hand(&mut state, ALICE, VALAKUT);

    play_land(&mut state, ALICE, valakut).unwrap();

    assert!(is_tapped(&state, valakut));
}

#[test]
fn sheltered_thicket_enters_tapped_as_a_mountain_forest() {
    let mut state = game();
    let thicket = in_hand(&mut state, ALICE, THICKET);

    play_land(&mut state, ALICE, thicket).unwrap();

    assert!(is_tapped(&state, thicket));
    let card = state.effective_card(thicket).unwrap();
    assert!(card.subtypes.contains(&MOUNTAIN.to_string()));
    assert!(card.subtypes.contains(&FOREST.to_string()));
}

// CR 702.29a: cycling works from the hand.
#[test]
fn sheltered_thicket_cycles_for_two_mana() {
    let mut state = game();
    let thicket = in_hand(&mut state, ALICE, THICKET);
    let top = in_library(&mut state, ALICE, &[MOUNTAIN])[0];
    add_mana(&mut state, ALICE, ManaType::Colorless, CYCLING_MANA);

    activate_ability(
        &mut state,
        ALICE,
        thicket,
        CYCLING,
        vec![],
        &[paid(ManaType::Colorless, CYCLING_MANA)],
    )
    .unwrap();
    resolve(&mut state);

    assert!(hand(&state, ALICE).contains(&top));
    assert!(!hand(&state, ALICE).contains(&thicket));
}
