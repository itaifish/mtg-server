use super::tests_support::{
    main_phase_game, on_battlefield, pass_all, push_ability, registered, ALICE,
};
use crate::game::effect::{Effect, LibraryFilter};
use crate::game::state::tests_helper::add_to_hand;

const LABYRINTH_MANA_VALUE: u32 = 7;

fn labyrinth_filter() -> LibraryFilter {
    LibraryFilter {
        colorless: true,
        mana_value_at_least: Some(LABYRINTH_MANA_VALUE),
        ..Default::default()
    }
}

#[test]
fn ugins_labyrinth_asks_nothing_without_a_card_to_exile() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, ALICE, registered("Ugin's Labyrinth"));
    add_to_hand(&mut state, "Grizzly Bears", ALICE);
    push_ability(
        &mut state,
        ALICE,
        land,
        Effect::Imprint {
            filter: labyrinth_filter(),
        },
        vec![],
    );

    pass_all(&mut state).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.stack.is_empty());
}
