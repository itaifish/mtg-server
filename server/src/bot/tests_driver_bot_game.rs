//! Which games a handler kicks the bot with. These tests need no database.

use mtg_engine::game::state::{GameState, GameStatus, Player};
use mtg_engine::soak::Deck;

use super::driver::BotGame;
use super::seat::waits_on;
use super::tests_support::{Table, BOT, GAME_SEED, HUMAN};

const GAME_ID: &str = "game";
const GAME_NAME: &str = "Between people";
const FIRST_NAME: &str = "Person";
const SECOND_NAME: &str = "Stranger";
const SECOND: &str = "stranger";

fn table() -> Table {
    Table::new(Deck::BorosEnergy, Deck::RubyStorm)
}

#[test]
fn a_game_that_waits_on_the_person_is_not_kicked() {
    let mut table = table();
    let finished = table.play_while(None, |table| {
        table.state.status != GameStatus::InProgress || waits_on(&table.state, BOT)
    });
    assert!(!finished, "the game ended before it waited on the person");

    assert!(BotGame::of(&table.state).is_none());
}

#[test]
fn a_game_that_waits_on_the_bot_is_kicked() {
    let mut table = table();
    let finished = table.play_while(None, |table| !waits_on(&table.state, BOT));
    assert!(!finished, "the game ended before it waited on the bot");

    assert!(BotGame::of(&table.state).is_some());
}

#[test]
fn a_finished_game_is_kicked_so_that_its_seat_is_dropped() {
    let mut table = table();
    table.state.status = GameStatus::Finished;
    assert!(!waits_on(&table.state, BOT));

    assert!(BotGame::of(&table.state).is_some());
}

#[test]
fn a_game_between_people_is_not_kicked() {
    let mut state = GameState::new(
        GAME_ID,
        GAME_NAME,
        vec![
            Player::new(HUMAN, FIRST_NAME),
            Player::new(SECOND, SECOND_NAME),
        ],
        GAME_SEED,
    );
    state.status = GameStatus::Finished;

    assert!(BotGame::of(&state).is_none());
}
