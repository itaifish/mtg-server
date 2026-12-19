use super::ability_cost::MANA_PAYMENT_REQUIRED;
use super::activate_ability;
use super::tests_support::{assert_illegal, main_phase_game, on_battlefield, registered, ALICE};
use crate::game::mana::{ManaType, SymbolPayment};

const SACRIFICE_FOR_LIFE: usize = 0;

// CR 732.1: an activation whose mana payment can't pay its cost is refused
// before it asks which permanent to sacrifice.
#[test]
fn an_unpayable_activation_is_refused_before_its_choices() {
    let mut state = main_phase_game();
    let claws = on_battlefield(&mut state, ALICE, registered("Claws of Gix"));

    assert_illegal(
        activate_ability(&mut state, ALICE, claws, SACRIFICE_FOR_LIFE, vec![], &[]),
        MANA_PAYMENT_REQUIRED,
    );
    let empty = [SymbolPayment { paid_with: vec![] }];
    assert!(
        activate_ability(&mut state, ALICE, claws, SACRIFICE_FOR_LIFE, vec![], &empty).is_err()
    );
    assert!(state.pending_decision.is_none());
}

#[test]
fn a_paid_activation_asks_for_its_choices() {
    let mut state = main_phase_game();
    let claws = on_battlefield(&mut state, ALICE, registered("Claws of Gix"));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Colorless, 1);
    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Colorless],
    }];

    activate_ability(
        &mut state,
        ALICE,
        claws,
        SACRIFICE_FOR_LIFE,
        vec![],
        &payment,
    )
    .unwrap();

    assert!(state.pending_decision.is_some());
}
