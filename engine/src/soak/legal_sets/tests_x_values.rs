use super::{check_actions, Tally};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::continuous::chosen_number_counter;

const PLAINS: usize = 3;
/// Prismatic Ending with X = 0 has mana value 1.
const FORBIDDEN_MANA_VALUE: u32 = 1;

/// Prismatic Ending has an X cost and a nonland permanent target. Sanctum
/// Prelate forbids the mana value that X = 0 gives, so the check has to
/// try an X that the engine accepts.
#[test]
fn a_listed_target_of_an_x_spell_survives_a_mana_value_prohibition() {
    let mut state = main_phase_game();
    let plains = card_by_name("Plains").unwrap();
    for _ in 0..PLAINS {
        on_battlefield(&mut state, ALICE, plains.clone());
    }
    on_battlefield(&mut state, BOB, creature(1, 1));
    let prelate = on_battlefield(
        &mut state,
        BOB,
        card_by_name("Sanctum Prelate").unwrap().clone(),
    );
    state
        .objects
        .get_mut(&prelate)
        .unwrap()
        .add_counters(chosen_number_counter(FORBIDDEN_MANA_VALUE), 1);
    let spell = in_hand(
        &mut state,
        ALICE,
        card_by_name("Prismatic Ending").unwrap().clone(),
    );
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == spell))
        .collect();
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert!(tally.listed_targets > 0);
    assert_eq!(tally.unsettled, 0);
}
