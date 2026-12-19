//! CR 603.6a: the creature cards Living End returns enter the battlefield
//! at the same time, so each sees all the others enter.

use super::tests_living_end_support::{yes_or_no, YES};
use super::tests_support::{
    add_mana, cast, game, in_graveyard, in_hand, in_library, resolve, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const GUIDE_OF_SOULS: &str = "Guide of Souls";
const BEARS: usize = 2;
/// Each Guide sees the other Guide and both Bears.
const TRIGGERS_PER_GUIDE: usize = 3;

fn triggers_from(state: &GameState, source: ObjectId) -> usize {
    let waiting = state
        .pending_triggers
        .iter()
        .filter(|trigger| trigger.source_id == source)
        .count();
    let on_stack = state
        .stack
        .entries()
        .iter()
        .filter(|entry| entry.source_id() == source)
        .count();
    waiting + on_stack
}

#[test]
fn each_returned_guide_of_souls_sees_every_other_returned_creature() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Living End"]);
    let guides = [
        in_graveyard(&mut state, BOB, GUIDE_OF_SOULS),
        in_graveyard(&mut state, BOB, GUIDE_OF_SOULS),
    ];
    for _ in 0..BEARS {
        in_graveyard(&mut state, BOB, "Grizzly Bears");
    }
    let outburst = in_hand(&mut state, ALICE, "Violent Outburst");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    cast(&mut state, ALICE, outburst, vec![]).unwrap();

    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    resolve(&mut state);

    assert!(state.simultaneous_entry.is_none(), "the group is closed");
    for guide in guides {
        assert!(state.battlefield.contains(&guide));
        assert_eq!(triggers_from(&state, guide), TRIGGERS_PER_GUIDE);
    }
}
