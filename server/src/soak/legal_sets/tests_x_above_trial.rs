use super::{check_actions, Tally};
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, ALICE, BOB};
use crate::engine::legal_actions::{for_player, LegalAction};

const PLAINS: usize = 3;

/// March of Otherworldly Light lists Ulamog, the Ceaseless Hunger, whose
/// mana value of 10 is above every X the check tries by default. The check
/// tries X = 10 too, so the listed target is not called refused.
#[test]
fn a_target_restricted_by_x_is_tried_at_its_mana_value() {
    let mut state = main_phase_game();
    let plains = card_by_name("Plains").unwrap();
    for _ in 0..PLAINS {
        on_battlefield(&mut state, ALICE, plains.clone());
    }
    on_battlefield(
        &mut state,
        BOB,
        card_by_name("Ulamog, the Ceaseless Hunger")
            .unwrap()
            .clone(),
    );
    let spell = in_hand(
        &mut state,
        ALICE,
        card_by_name("March of Otherworldly Light").unwrap().clone(),
    );
    let actions: Vec<LegalAction> = for_player(&state, ALICE)
        .into_iter()
        .filter(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == spell))
        .collect();
    let mut tally = Tally::default();

    let found = check_actions(&state, ALICE, &actions, &mut tally);

    assert_eq!(found, vec![]);
    assert!(tally.listed_targets > 0);
}
