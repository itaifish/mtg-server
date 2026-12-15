use super::card_name::card_names_public_first;
use super::tests_support::{in_hand, main_phase_game, on_battlefield, registered};
use crate::cards::all_card_names;

const ON_BATTLEFIELD: &str = "Mox Opal";
const IN_HAND: &str = "Galvanic Blast";
const PLAYER: &str = "alice";

fn position(names: &[String], name: &str) -> usize {
    names
        .iter()
        .position(|listed| listed == name)
        .unwrap_or_else(|| panic!("{name} is not offered"))
}

#[test]
fn card_names_offer_public_cards_first_and_every_name_once() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, PLAYER, registered(ON_BATTLEFIELD));
    in_hand(&mut state, PLAYER, registered(IN_HAND));

    let names = card_names_public_first(&state);

    assert_eq!(names[0], ON_BATTLEFIELD);
    assert_eq!(names.len(), all_card_names().len());
    let rest = &names[1..];
    assert!(rest.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(position(&names, IN_HAND) > position(&names, ON_BATTLEFIELD));
}

// A card in a hidden zone keeps its alphabetical place, so the order
// reveals nothing about the hand.
#[test]
fn a_card_in_hand_does_not_move_up_the_list() {
    let empty = main_phase_game();
    let mut with_hand = main_phase_game();
    in_hand(&mut with_hand, PLAYER, registered(IN_HAND));

    assert_eq!(
        card_names_public_first(&empty),
        card_names_public_first(&with_hand)
    );
}
