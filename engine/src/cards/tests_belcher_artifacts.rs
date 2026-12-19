use super::tests_belcher_support::{belch, BEARS, BELCHER, BLOOM, ISLAND, MOUNTAIN, STARTING_LIFE};
use super::tests_living_end_support::{resolve_top, start_next_upkeep, yes_or_no, YES};
use super::tests_ponza_support::library;
use super::tests_support::{
    game, in_hand, in_library, life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, activate_mana_ability};
use crate::game::card::ObjectId;
use crate::game::effect::living_end::time_counter;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const SUSPEND: usize = 0;
const TIME_COUNTERS: u32 = 3;
const BLOOM_MANA: u32 = 3;
const BLOOM_BLUE: usize = 1;
const NONLAND_ABOVE_LAND: usize = 3;

fn mana(state: &GameState, mana_type: ManaType) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

#[test]
fn charbelcher_with_no_land_in_the_library_deals_damage_equal_to_the_library() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let cards = in_library(&mut state, ALICE, &[BEARS, BELCHER, BLOOM, BEARS, BLOOM]);

    belch(&mut state, belcher, player(BOB));
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - cards.len() as i32);
    assert_eq!(library(&state, ALICE).len(), cards.len());
    assert!(state.objects[&belcher].tapped);
}

#[test]
fn charbelcher_stops_at_the_first_land_and_counts_the_nonland_cards_above_it() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let mut names = vec![BEARS, BEARS, ISLAND];
    names.extend([BEARS; NONLAND_ABOVE_LAND]);
    let cards = in_library(&mut state, ALICE, &names);
    let island = cards[2];

    belch(&mut state, belcher, player(BOB));
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - NONLAND_ABOVE_LAND as i32);
    let bottom: Vec<ObjectId> = library(&state, ALICE)
        .into_iter()
        .take(NONLAND_ABOVE_LAND + 1)
        .collect();
    assert!(bottom.contains(&island));
}

#[test]
fn charbelcher_deals_double_damage_when_the_land_is_a_mountain() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let mut names = vec![MOUNTAIN];
    names.extend([BEARS; NONLAND_ABOVE_LAND]);
    in_library(&mut state, ALICE, &names);

    belch(&mut state, belcher, player(BOB));
    resolve(&mut state);

    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - 2 * NONLAND_ABOVE_LAND as i32
    );
}

#[test]
fn charbelcher_can_target_a_creature() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let bears = permanent(&mut state, BOB, BEARS);
    in_library(&mut state, ALICE, &[BEARS, BEARS]);

    belch(&mut state, belcher, object(bears));
    resolve(&mut state);

    assert!(!state.battlefield.contains(&bears));
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 702.62a: suspending costs {0} and doesn't use the stack.
#[test]
fn lotus_bloom_is_suspended_for_nothing_with_three_time_counters() {
    let mut state = game();
    let bloom = in_hand(&mut state, ALICE, BLOOM);

    activate_ability(&mut state, ALICE, bloom, SUSPEND, vec![], &[]).unwrap();

    assert!(state.exile.contains(&bloom));
    assert!(state.stack.is_empty());
    assert_eq!(
        state.objects[&bloom].counter_count(&time_counter()),
        TIME_COUNTERS
    );
}

#[test]
fn lotus_bloom_comes_off_suspend_onto_the_battlefield() {
    let mut state = game();
    let bloom = in_hand(&mut state, ALICE, BLOOM);
    activate_ability(&mut state, ALICE, bloom, SUSPEND, vec![], &[]).unwrap();

    for _ in 0..TIME_COUNTERS {
        start_next_upkeep(&mut state);
        resolve_top(&mut state);
    }
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    resolve(&mut state);

    assert!(state.battlefield.contains(&bloom));
}

#[test]
fn lotus_bloom_sacrifices_for_three_mana_of_one_color() {
    let mut state = game();
    let bloom = permanent(&mut state, ALICE, BLOOM);

    activate_mana_ability(&mut state, ALICE, bloom, BLOOM_BLUE).unwrap();

    assert_eq!(mana(&state, ManaType::Blue), BLOOM_MANA);
    assert!(!state.battlefield.contains(&bloom));
}
