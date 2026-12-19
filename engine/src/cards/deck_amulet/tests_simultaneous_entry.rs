use super::tests_support::enter_primeval_titan;
use crate::cards::tests_amulet_lands::choose_named;
use crate::cards::tests_support::{answer, game, in_library, object, permanent, ALICE};
use crate::game::card::ObjectId;
use crate::game::state::{DecisionAnswer, GameState};

const FORESTS_IN_PLAY: usize = 4;
const FORESTS_FOUND: usize = 2;

fn answer_targets_with(state: &mut GameState, target: ObjectId) {
    while state.pending_decision.is_some() {
        answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    }
}

/// CR 603.6a: the two Forests Primeval Titan finds enter in one event, so
/// each sees the other. With four Forests already there, each new Forest
/// sees five other Forests and triggers Roiling Canopy.
#[test]
fn roiling_canopy_triggers_for_each_forest_that_enters_together() {
    let mut state = game();
    let canopy = permanent(&mut state, ALICE, "Roiling Canopy");
    for _ in 0..FORESTS_IN_PLAY {
        permanent(&mut state, ALICE, "Forest");
    }
    in_library(&mut state, ALICE, &["Forest"; FORESTS_FOUND]);
    let titan = enter_primeval_titan(&mut state);
    choose_named(&mut state, ALICE, "Forest");
    choose_named(&mut state, ALICE, "Forest");
    answer_targets_with(&mut state, titan);

    let triggers = state
        .stack
        .entries()
        .iter()
        .filter(|entry| entry.source_id() == canopy)
        .count();
    assert_eq!(triggers, FORESTS_FOUND);
}
