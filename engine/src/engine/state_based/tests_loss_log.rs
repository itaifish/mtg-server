use super::*;
use crate::game::state::tests_helper::two_player_game;

fn log_texts(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn lost_line(state: &GameState) -> String {
    let name = state.players[0].name.clone();
    log_texts(state)
        .into_iter()
        .find(|text| text.starts_with(&format!("{name} lost the game: ")))
        .expect("the loss is logged")
}

#[test]
fn a_loss_to_an_effect_names_the_effect() {
    let mut state = two_player_game();
    state.players[0].lost_to_effect = true;
    check(&mut state);
    assert!(state.players[0].has_lost);
    assert!(lost_line(&state).ends_with(LOSS_REASON_EFFECT_TEXT));
}

#[test]
fn a_loss_at_zero_life_names_the_life_total() {
    let mut state = two_player_game();
    state.players[0].life_total = 0;
    check(&mut state);
    assert!(lost_line(&state).ends_with(LOSS_REASON_LIFE_TEXT));
}

#[test]
fn a_loss_to_poison_names_the_counters() {
    let mut state = two_player_game();
    state.players[0].poison_counters = LETHAL_POISON_COUNTERS;
    check(&mut state);
    assert!(lost_line(&state).ends_with(LOSS_REASON_POISON_TEXT));
}

#[test]
fn a_healthy_player_gets_no_loss_line() {
    let mut state = two_player_game();
    check(&mut state);
    assert!(!log_texts(&state)
        .iter()
        .any(|text| text.contains(" lost the game: ")));
}

const LOSS_REASON_EFFECT_TEXT: &str = "a card's effect";
const LOSS_REASON_LIFE_TEXT: &str = "life total of 0 or less";
const LOSS_REASON_POISON_TEXT: &str = "ten or more poison counters";
