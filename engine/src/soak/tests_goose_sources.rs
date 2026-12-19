use super::mana::{mana_sources, survivable_sources};
use crate::cards::tokens;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::for_player;
use crate::game::card::CardDefinition;

// Two Gilded Geese list "{T}, Sacrifice a Food" with one Food on the
// battlefield, and the second activation would be refused.
#[test]
fn the_bot_does_not_tap_a_source_that_sacrifices_another_permanent() {
    let mut state = main_phase_game();
    let first = on_battlefield(&mut state, ALICE, registered("Gilded Goose"));
    let second = on_battlefield(&mut state, ALICE, registered("Gilded Goose"));
    let forest = on_battlefield(&mut state, ALICE, registered("Forest"));
    on_battlefield(&mut state, ALICE, CardDefinition::from(tokens::food()));

    let listed = mana_sources(&for_player(&state, ALICE));
    assert!(listed.iter().any(|source| source.object_id == first));
    let sources: Vec<_> = survivable_sources(&state, ALICE, listed)
        .iter()
        .map(|source| source.object_id)
        .collect();

    assert_eq!(sources, vec![forest]);
    assert!(!sources.contains(&second));
}
