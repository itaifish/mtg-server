use std::sync::Arc;

use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, GameStatus, Player};
use mtg_engine::soak::Deck;
use mtg_server_sdk::input::GetBotOpponentInput;
use mtg_server_sdk::model::{
    BotOpponent as BotOpponentInput, DeckCardCount, DeckCardName, Decklist, DecklistEntry,
};
use mtg_server_sdk::server::request::extension::Extension;

use super::bot_opponent::{get_bot_opponent, seat_bot};
use super::lobby::{load_decklist, seating_refusal};
use crate::bot::tests_support::{bot_input, client_deck, RowHashPolicy};
use crate::bot::{BotDrivers, BotOpponent, BOT_PLAYER_NAME};
use crate::game_seed::GameSeed;

const HUMAN: &str = "human";
const TEST_RNG_SEED: u64 = 42;
const UNKNOWN_CARD: &str = "Nonexistent Card";
const TRAINED_DECK_IDS: [&str; 2] = ["ruby-storm", "esper-goryos"];

fn offered() -> BotOpponent {
    BotOpponent::Available(Arc::new(RowHashPolicy))
}

fn not_offered() -> BotOpponent {
    BotOpponent::configured(None, None)
}

/// A new game with the person seated and their deck loaded, as `create_game`
/// has it before it seats the bot.
fn new_game(deck: Deck) -> GameState {
    let mut state = GameState::new(
        "game",
        "Against the bot",
        vec![Player::new(HUMAN, "Person")],
        TEST_RNG_SEED,
    );
    let (main, sideboard) = client_deck(deck);
    load_decklist(&mut state, HUMAN, Format::Modern, &main, Some(&sideboard))
        .unwrap_or_else(|error| panic!("the person's deck loads: {}", error.0));
    state
}

fn seat(
    offered: &BotOpponent,
    state: &mut GameState,
    bot: &BotOpponentInput,
) -> Result<(), String> {
    let (main, sideboard) = client_deck(Deck::BorosEnergy);
    seat_bot(
        offered,
        state,
        Format::Modern,
        HUMAN,
        (&main, &sideboard),
        bot,
    )
    .map(|_| ())
    .map_err(|error| error.0)
}

fn drivers(offered: BotOpponent) -> Arc<BotDrivers> {
    BotDrivers::new(offered, GameSeed::parse(None).expect("an unpinned seed"))
}

#[tokio::test]
async fn the_lobby_learns_that_no_bot_is_offered_and_why() {
    let output = get_bot_opponent(GetBotOpponentInput {}, Extension(drivers(not_offered())))
        .await
        .unwrap_or_else(|_| panic!("the availability is read"));

    assert!(!output.available);
    let reason = output.unavailable_reason.expect("a reason");
    assert!(!reason.is_empty());
    assert_eq!(output.trained_deck_ids, TRAINED_DECK_IDS);
}

#[tokio::test]
async fn the_lobby_learns_that_the_bot_is_offered() {
    let output = get_bot_opponent(GetBotOpponentInput {}, Extension(drivers(offered())))
        .await
        .unwrap_or_else(|_| panic!("the availability is read"));

    assert!(output.available);
    assert_eq!(output.unavailable_reason, None);
}

#[test]
fn no_bot_is_seated_while_none_is_offered() {
    let mut state = new_game(Deck::BorosEnergy);
    let why = not_offered().unavailable().expect("no bot is offered");

    let refused = seat(&not_offered(), &mut state, &bot_input(Deck::RubyStorm));

    assert_eq!(refused, Err(why.reason().to_string()));
    assert_eq!(state.players.len(), 1);
    assert_eq!(state.status, GameStatus::WaitingForPlayers);
}

#[test]
fn the_bot_is_seated_ready_and_the_game_starts_with_no_seat_to_join() {
    let mut state = new_game(Deck::BorosEnergy);

    let (main, sideboard) = client_deck(Deck::BorosEnergy);

    let bot_seat = seat_bot(
        &offered(),
        &mut state,
        Format::Modern,
        HUMAN,
        (&main, &sideboard),
        &bot_input(Deck::RubyStorm),
    )
    .unwrap_or_else(|error| panic!("the bot is seated: {}", error.0));

    assert!(bot_seat.bot);
    let bot = state
        .get_player(&bot_seat.player_id)
        .expect("the bot is in the game");
    assert!(bot.bot);
    assert_eq!(bot.name, BOT_PLAYER_NAME);
    assert!(state.players.iter().all(|player| player.pregame.ready));
    assert!(!state.get_player(HUMAN).expect("the person").bot);
    assert_eq!(state.status, GameStatus::ChoosingPlayOrder);
    assert!(seating_refusal(&state).is_some());
    let bot_cards = &state.player_zones[&bot_seat.player_id];
    assert!(!bot_cards.library.is_empty());
    assert!(!bot_cards.sideboard.is_empty());
}

#[test]
fn a_bot_deck_the_format_does_not_allow_seats_no_bot() {
    let mut state = new_game(Deck::BorosEnergy);
    let illegal = BotOpponentInput {
        decklist: Decklist::try_from(vec![DecklistEntry {
            card_name: DeckCardName::try_from(UNKNOWN_CARD.to_string()).expect("a card name"),
            count: DeckCardCount::try_from(1).expect("a card count"),
        }])
        .expect("a decklist"),
        sideboard: None,
    };

    let refused = seat(&offered(), &mut state, &illegal);

    assert!(refused.is_err());
    assert_eq!(state.players.len(), 1);
    assert_eq!(state.status, GameStatus::WaitingForPlayers);
}
