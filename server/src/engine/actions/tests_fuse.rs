use super::cast::{check_fuse_zone, FUSE_ONLY_FROM_HAND};
use super::tests_support::{
    assert_illegal, creature, in_hand, main_phase_game, on_battlefield, ALICE,
};
use crate::game::casting::CastingRules;

const SINGLE_HALF: u32 = 0;
const FUSED: u32 = 2;

fn fuse_rules() -> CastingRules {
    CastingRules {
        fused_mode: Some(FUSED),
        ..Default::default()
    }
}

#[test]
fn both_halves_can_be_cast_together_from_the_hand() {
    let mut state = main_phase_game();
    let card = in_hand(&mut state, ALICE, creature(1, 1));

    assert!(check_fuse_zone(&state, &fuse_rules(), card, &[FUSED]).is_ok());
}

#[test]
fn both_halves_cannot_be_cast_together_from_another_zone() {
    let mut state = main_phase_game();
    let card = on_battlefield(&mut state, ALICE, creature(1, 1));

    assert_illegal(
        check_fuse_zone(&state, &fuse_rules(), card, &[FUSED]),
        FUSE_ONLY_FROM_HAND,
    );
    assert!(check_fuse_zone(&state, &fuse_rules(), card, &[SINGLE_HALF]).is_ok());
}
