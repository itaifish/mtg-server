use super::{has_complete_matching, hopcroft_karp};

#[test]
fn a_matching_moves_an_earlier_slot_to_free_a_target() {
    // Slot 0 may take target 0 or 1, slot 1 only target 0.
    let slots = vec![vec![0, 1], vec![0]];
    assert_eq!(hopcroft_karp(&slots, 2), vec![Some(1), Some(0)]);
}

#[test]
fn two_slots_with_one_target_have_no_complete_matching() {
    let slots = vec![vec![0], vec![0]];
    assert!(!has_complete_matching(&slots, 1));
}

#[test]
fn no_slots_match_trivially() {
    assert!(has_complete_matching(&[], 0));
}
