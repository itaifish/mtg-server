use mtg_engine::game::state::GameStatus;
use mtg_engine::soak::Deck;

use super::tests_support::Table;

#[test]
fn the_purposeful_bot_plays_every_decision_when_the_server_has_no_policy() {
    let mut table = Table::new(Deck::BorosEnergy, Deck::RubyStorm);

    let finished = table.play(None);

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert_eq!(table.state.status, GameStatus::Finished);
    assert!(table.tally.fallback > 0, "{:?}", table.tally);
    assert_eq!(table.tally.policy, 0, "{:?}", table.tally);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
    assert_eq!(table.tally.last_resort, 0, "{:?}", table.tally);
}
