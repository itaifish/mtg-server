use super::failure::FailureKind;
use super::invariants::{check, step_mark, Baseline};
use super::matchup::{new_lobby, FIRST_SEAT, MATCHUPS};
use super::style::Style;
use crate::game::card::CardInstance;
use crate::game::stack::StackEntry;
use crate::game::state::GameState;

const SEED: u64 = 7;
const NO_X: u32 = 0;

fn violation(state: &GameState, baseline: &Baseline) -> Option<FailureKind> {
    check(state, baseline, step_mark(state), true)
        .err()
        .map(|failure| failure.kind)
}

/// CR 707.10: a replicate copy of a spell on the stack has no card, so the
/// cards its controller owns do not change.
#[test]
fn a_spell_copy_on_the_stack_is_not_a_card() {
    let mut state = new_lobby(MATCHUPS[0], SEED, Style::Classic).state;
    let baseline = Baseline::of(&state);
    let original = *state.player_zones[FIRST_SEAT].library.last().unwrap();
    let definition = state.objects[&original].definition.clone();
    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, FIRST_SEAT, definition);
    copy.is_copy = true;
    state.objects.insert(copy_id, copy);
    state.push_to_stack(StackEntry::spell(copy_id, FIRST_SEAT, vec![], NO_X));

    assert_eq!(violation(&state, &baseline), None);
}
