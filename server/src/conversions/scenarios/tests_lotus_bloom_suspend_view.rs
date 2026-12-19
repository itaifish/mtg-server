use mtg_engine::cards::tests_belcher_support::BLOOM;
use mtg_engine::cards::tests_living_end_support::{resolve_top, start_next_upkeep};
use mtg_engine::cards::tests_support::{definition, game, in_hand, ALICE, BOB};
use mtg_engine::engine::actions::activate::ability_description;
use mtg_engine::engine::actions::activate_ability;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::GameState;
use mtg_engine::game::zone::ZoneType;

use crate::conversions::game_state_output;

const SUSPEND: usize = 0;
const TIME_COUNTERS: i32 = 3;
const TIME_LABEL: &str = "time";
const SUSPEND_DESCRIPTION: &str =
    "{0}, Exile this card: Suspend this card with three time counters on it";
const TIME_COUNTER_REMOVED: &str = "Lotus Bloom lost a time counter and has 2 left";

fn suspend_bloom(state: &mut GameState) -> ObjectId {
    let bloom = in_hand(state, ALICE, BLOOM);
    activate_ability(state, ALICE, bloom, SUSPEND, vec![], &[]).unwrap();
    bloom
}

fn exiled_time_counters(state: &GameState, viewer: &str, card: ObjectId) -> Option<i32> {
    let exile = game_state_output(state, Some(viewer)).exile.unwrap();
    let shown = exile
        .iter()
        .find(|info| info.object_id == card as i64)
        .expect("the suspended card in exile");
    shown
        .counters
        .as_ref()?
        .iter()
        .find(|counter| counter.label == TIME_LABEL)
        .map(|counter| counter.count)
}

// CR 702.62a: "Suspend 3\u{2014}{0}" costs {0}.
#[test]
fn lotus_bloom_suspend_describes_its_zero_cost() {
    let bloom = definition(BLOOM);
    let suspend = &bloom.abilities.activated[&ZoneType::Hand][SUSPEND];

    assert_eq!(ability_description(suspend), SUSPEND_DESCRIPTION);
}

// CR 702.62b: both players see the time counters on a suspended card.
#[test]
fn both_players_see_the_time_counters_on_a_suspended_lotus_bloom() {
    let mut state = game();
    let bloom = suspend_bloom(&mut state);

    for viewer in [ALICE, BOB] {
        assert_eq!(
            exiled_time_counters(&state, viewer, bloom),
            Some(TIME_COUNTERS)
        );
    }
}

#[test]
fn removing_a_time_counter_from_lotus_bloom_is_logged() {
    let mut state = game();
    suspend_bloom(&mut state);

    start_next_upkeep(&mut state);
    resolve_top(&mut state);

    assert!(state
        .event_log
        .entries()
        .any(|entry| entry.display_text() == TIME_COUNTER_REMOVED));
}
