use super::tests::{finish_current, ALICE, BOB, FIRST_GAME};
use super::{DeckCard, MatchDeck, MatchLength, MatchSeat, MatchState, PlayOrDraw};
use crate::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD};
use crate::deck::format::Format;

const NEXT_GAME: &str = "game-2";
const RNG_SEED: u64 = 99;

fn cards(list: &[(&str, u32)]) -> Vec<DeckCard> {
    list.iter()
        .map(|(name, count)| DeckCard {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}

fn boros() -> MatchDeck {
    MatchDeck {
        main: cards(&BOROS_MAIN),
        sideboard: cards(&BOROS_SIDEBOARD),
    }
}

/// Alice plays against the bot in Bob's seat.
fn match_against_bot() -> MatchState {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", boros()),
        FIRST_GAME,
        None,
    );
    state.add_seat(MatchSeat::bot(BOB, "Bot", boros()));
    state
}

#[test]
fn a_bot_seat_changes_nothing_during_a_game() {
    let mut state = match_against_bot();
    let before = state.clone();

    state.settle_bot_seats();

    assert_eq!(state, before);
}

#[test]
fn a_bot_that_lost_submits_its_deck_and_takes_the_first_turn() {
    let mut state = match_against_bot();
    finish_current(&mut state, &[BOB], ALICE);

    state.settle_bot_seats();

    let bot = state.seat(BOB).expect("the bot seat");
    assert!(bot.deck_submitted);
    assert_eq!(bot.deck, bot.registered);
    assert_eq!(state.play_or_draw, Some(PlayOrDraw::Play));
    assert!(!state.seat(ALICE).expect("the human seat").deck_submitted);
}

#[test]
fn a_bot_that_won_leaves_the_choice_to_the_human() {
    let mut state = match_against_bot();
    finish_current(&mut state, &[ALICE], ALICE);

    state.settle_bot_seats();

    assert!(state.seat(BOB).expect("the bot seat").deck_submitted);
    assert_eq!(state.play_or_draw, None);
}

#[test]
fn the_next_game_keeps_the_bot_seat() {
    let mut state = match_against_bot();
    finish_current(&mut state, &[BOB], ALICE);
    state.settle_bot_seats();
    state
        .submit_deck(ALICE, boros(), Format::Modern)
        .expect("the human submits a deck");

    let game = state
        .next_game(NEXT_GAME, RNG_SEED)
        .expect("the next game starts");

    assert!(game.get_player(BOB).expect("the bot").bot);
    assert!(!game.get_player(ALICE).expect("the human").bot);
    assert_eq!(
        game.starting_turn_order.first().map(String::as_str),
        Some(BOB)
    );
}

#[test]
fn a_stored_seat_without_the_flag_is_a_human_seat() {
    let human = MatchSeat::new(ALICE, "Alice", MatchDeck::default());
    let stored = serde_json::to_value(&human).expect("a seat serializes");

    assert!(stored.get("bot").is_none());
    let read: MatchSeat = serde_json::from_value(stored).expect("a seat deserializes");
    assert!(!read.bot);
}
