use super::tests::{finish_current, ALICE, BOB, FIRST_GAME};
use super::{DeckCard, MatchDeck, MatchLength, MatchSeat, MatchState, PlayOrDraw};
use crate::cards::tests_decklists::{BOROS_MAIN, BOROS_SIDEBOARD};
use crate::deck::format::Format;
use crate::game::state::{GameClock, GameStatus, TimeBank};

const NEXT_GAME: &str = "game-2";
const RNG_SEED: u64 = 99;
/// CR 103.5
const OPENING_HAND: usize = 7;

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

fn count(cards: &[DeckCard]) -> usize {
    cards.iter().map(|card| card.count as usize).sum()
}

fn boros_match() -> MatchState {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", boros()),
        FIRST_GAME,
        Some(GameClock::new(TimeBank::Ten)),
    );
    state.add_seat(MatchSeat::new(BOB, "Bob", boros()));
    state
}

#[test]
fn the_next_game_waits_for_both_decks_and_the_choice() {
    let mut state = boros_match();
    finish_current(&mut state, &[BOB], ALICE);
    state.submit_deck(ALICE, boros(), Format::Modern).unwrap();

    assert!(state.next_game(NEXT_GAME, RNG_SEED).is_err());
}

#[test]
fn the_next_game_seats_the_same_players_with_their_new_decks() {
    let mut state = boros_match();
    finish_current(&mut state, &[BOB], ALICE);
    state.submit_deck(ALICE, boros(), Format::Modern).unwrap();
    state.submit_deck(BOB, boros(), Format::Modern).unwrap();
    state.choose_play_or_draw(BOB, PlayOrDraw::Draw).unwrap();

    let game = state.next_game(NEXT_GAME, RNG_SEED).unwrap();

    assert_eq!(game.game_id, NEXT_GAME);
    assert_eq!(game.name, "Test (game 2)");
    assert_eq!(game.status, GameStatus::ResolvingMulligans);
    assert_eq!(game.play_order_chooser.as_deref(), Some(BOB));
    assert_eq!(
        game.starting_turn_order,
        vec![ALICE.to_string(), BOB.to_string()]
    );
    assert_eq!(game.timing.clock, state.clock);
    for player in [ALICE, BOB] {
        let zones = &game.player_zones[player];
        assert_eq!(zones.hand.len(), OPENING_HAND);
        assert_eq!(zones.library.len() + zones.hand.len(), count(&boros().main));
        assert_eq!(zones.sideboard.len(), count(&boros().sideboard));
    }
}

#[test]
fn the_chooser_who_plays_takes_the_first_turn() {
    let mut state = boros_match();
    finish_current(&mut state, &[BOB], ALICE);
    state.submit_deck(ALICE, boros(), Format::Modern).unwrap();
    state.submit_deck(BOB, boros(), Format::Modern).unwrap();
    state.choose_play_or_draw(BOB, PlayOrDraw::Play).unwrap();

    let game = state.next_game(NEXT_GAME, RNG_SEED).unwrap();

    assert_eq!(
        game.starting_turn_order.first().map(String::as_str),
        Some(BOB)
    );
}

#[test]
fn an_illegal_swap_is_refused_and_keeps_the_last_deck() {
    let mut state = boros_match();
    finish_current(&mut state, &[BOB], ALICE);
    let mut short = boros();
    short.main.pop();

    assert!(state.submit_deck(ALICE, short, Format::Modern).is_err());
    let seat = state.seat(ALICE).unwrap();
    assert_eq!(seat.deck, boros());
    assert!(!seat.deck_submitted);
}
