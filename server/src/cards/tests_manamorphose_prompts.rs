//! Manamorphose asks for the color of each of its two mana with a prompt
//! that says which one.

use super::tests_support::{add_mana, answer, cast, game, in_hand, in_library, resolve, ALICE};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::PlayerSpec;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const MANAMORPHOSE: &str = "Manamorphose";
const LIBRARY_CARD: &str = "Mountain";
const TWO_RED: u32 = 2;
const ONE_MANA: u32 = 1;
const RED_OPTION: u32 = 3;
const FIRST_PROMPT: &str = "Choose the color of the first of two mana to add";
const SECOND_PROMPT: &str = "Choose the color of the second of two mana to add";
const STORED_SECOND_MANA: &str = r#"{"AddManaAnyColor":{"remaining":1,"player":"Controller"}}"#;

fn prompt(state: &GameState) -> &str {
    &state
        .pending_decision
        .as_ref()
        .expect("a color choice")
        .prompt
}

#[test]
fn manamorphose_asks_for_the_first_then_the_second_of_two_mana() {
    let mut state = game();
    let manamorphose = in_hand(&mut state, ALICE, MANAMORPHOSE);
    in_library(&mut state, ALICE, &[LIBRARY_CARD]);
    add_mana(&mut state, ALICE, ManaType::Red, TWO_RED);
    cast(&mut state, ALICE, manamorphose, vec![]).unwrap();

    resolve(&mut state);
    assert_eq!(prompt(&state), FIRST_PROMPT);

    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![RED_OPTION]));
    assert_eq!(prompt(&state), SECOND_PROMPT);
}

#[test]
fn a_mana_choice_stored_without_the_mana_added_reads_as_none_added() {
    let stored: ComboEffect = serde_json::from_str(STORED_SECOND_MANA).unwrap();

    assert_eq!(
        stored,
        ComboEffect::mana_of_any_color(ONE_MANA, PlayerSpec::Controller)
    );
}

#[test]
fn a_choice_with_no_mana_added_is_stored_without_the_count() {
    let effect = ComboEffect::mana_of_any_color(ONE_MANA, PlayerSpec::Controller);

    assert_eq!(serde_json::to_string(&effect).unwrap(), STORED_SECOND_MANA);
}
