use super::tests_affinity_support::{choose, is_on_battlefield};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, in_hand, in_library, life, permanent, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::pool;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, check_state_and_triggers, pass_priority,
};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionKind, GameState};

const CITY: &str = "City of Brass";
const CATACOMBS: &str = "Verdant Catacombs";
const FAMILIAR: &str = "Cauldron Familiar";
const BLACK_MANA: usize = 2;
const RED_MANA: usize = 0;
const FETCH: usize = 0;
const STARTING_LIFE: i32 = 20;
const FIND_NOTHING: &str = "Find nothing";

fn options(state: &GameState) -> Vec<String> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

// CR 601.2g, 603.3: the land is tapped for a spell, so the ability goes
// on the stack after the spell is cast and resolves before it.
#[test]
fn city_of_brass_deals_damage_after_the_spell_it_pays_for_is_cast() {
    let mut state = game();
    let city = permanent(&mut state, ALICE, CITY);
    let familiar = in_hand(&mut state, ALICE, FAMILIAR);

    activate_mana_ability(&mut state, ALICE, city, BLACK_MANA).unwrap();
    assert_eq!(pool(&state, ALICE, ManaType::Black), 1);
    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);

    cast(&mut state, ALICE, familiar, vec![]).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    assert!(!is_on_battlefield(&state, familiar));
    settle(&mut state);
    assert!(is_on_battlefield(&state, familiar));
}

#[test]
fn city_of_brass_deals_damage_when_its_controller_passes_after_tapping_it() {
    let mut state = game();
    let city = permanent(&mut state, ALICE, CITY);

    activate_mana_ability(&mut state, ALICE, city, BLACK_MANA).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    assert_eq!(state.stack.len(), 1);
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn two_cities_of_brass_deal_one_damage_each() {
    let mut state = game();
    let first = permanent(&mut state, ALICE, CITY);
    let second = permanent(&mut state, ALICE, CITY);

    activate_mana_ability(&mut state, ALICE, first, BLACK_MANA).unwrap();
    activate_mana_ability(&mut state, ALICE, second, BLACK_MANA).unwrap();
    assert!(state.stack.is_empty());
    pass_priority(&mut state, ALICE).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
}

// CR 603.2e: the ability triggers when the land becomes tapped for a
// reason other than its mana ability.
#[test]
fn city_of_brass_deals_damage_when_an_effect_taps_it() {
    let mut state = game();
    let city = permanent(&mut state, ALICE, CITY);

    state.tap_permanent(city);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(state.objects[&city].tapped);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
}

// CR 305.7: under Blood Moon the land is a Mountain with no other ability.
#[test]
fn city_of_brass_under_blood_moon_is_a_mountain_that_deals_no_damage() {
    let mut state = game();
    let city = permanent(&mut state, ALICE, CITY);
    permanent(&mut state, BOB, "Blood Moon");

    activate_mana_ability(&mut state, ALICE, city, RED_MANA).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::Red), 1);
    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn verdant_catacombs_finds_a_swamp_or_a_forest() {
    let mut state = game();
    let catacombs = permanent(&mut state, ALICE, CATACOMBS);
    let cards = in_library(
        &mut state,
        ALICE,
        &["Sacred Foundry", "Overgrown Tomb", "Dryad Arbor", "Plains"],
    );
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    activate_ability(&mut state, ALICE, catacombs, FETCH, vec![], &[]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    resolve(&mut state);

    let offered = options(&state);
    assert_eq!(offered, vec!["Dryad Arbor", "Overgrown Tomb", FIND_NOTHING]);
    choose(&mut state, ALICE, "Dryad Arbor");
    assert!(is_on_battlefield(&state, cards[2]));
}
