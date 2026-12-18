use super::cast::NOT_ENOUGH_MANA;
use super::mana_payment::{can_pay_with_sources, pay_with_sources};
use super::tests_support::{assert_illegal, land, main_phase_game, on_battlefield, ALICE};
use crate::game::ability::ActivatedAbility;
use crate::game::card::ObjectId;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

fn red_source(state: &mut GameState) -> ObjectId {
    let mut definition = land();
    definition.abilities.activated.insert(
        ZoneType::Battlefield,
        vec![ActivatedAbility::tap_for(ManaType::Red)],
    );
    on_battlefield(state, ALICE, definition)
}

fn generic(amount: u32) -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Generic(amount)],
    }
}

#[test]
fn a_cost_the_sources_cover_taps_them_and_empties_the_pool() {
    let mut state = main_phase_game();
    let first = red_source(&mut state);
    let second = red_source(&mut state);

    assert!(can_pay_with_sources(&state, ALICE, &generic(2)));
    pay_with_sources(&mut state, ALICE, &generic(2)).unwrap();

    assert!(state.objects[&first].tapped);
    assert!(state.objects[&second].tapped);
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        0
    );
}

#[test]
fn a_cost_the_sources_cannot_cover_leaves_every_source_untapped() {
    let mut state = main_phase_game();
    let source = red_source(&mut state);

    assert!(!can_pay_with_sources(&state, ALICE, &generic(2)));
    assert_illegal(
        pay_with_sources(&mut state, ALICE, &generic(2)),
        NOT_ENOUGH_MANA,
    );

    assert!(!state.objects[&source].tapped);
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        0
    );
}
