use super::{
    GameResult, MatchDeck, MatchError, MatchLength, MatchOutcome, MatchSeat, MatchState,
    MatchStatus, PlayOrDraw, MATCH_IS_OVER, NOT_SIDEBOARDING, NOT_THE_CHOOSER, NO_OPPONENT,
};
use crate::deck::format::Format;
use crate::game::state::{GameState, GameStatus, Player};

pub(super) const ALICE: &str = "alice";
pub(super) const BOB: &str = "bob";
pub(super) const FIRST_GAME: &str = "game-1";
const TEST_RNG_SEED: u64 = 7;

pub(super) fn seat(player_id: &str) -> MatchSeat {
    MatchSeat::new(player_id, player_id, MatchDeck::default())
}

pub(super) fn two_seat_match(length: MatchLength) -> MatchState {
    let mut state = MatchState::new("match", "Test", length, seat(ALICE), FIRST_GAME, None);
    state.add_seat(seat(BOB));
    state
}

/// The finished game `game_id`, in which every player in `losers` lost.
/// `chooser` picked who played first.
pub(super) fn finished_game(game_id: &str, losers: &[&str], chooser: &str) -> GameState {
    let mut game = GameState::new(
        game_id,
        "Test",
        vec![Player::new(ALICE, "Alice"), Player::new(BOB, "Bob")],
        TEST_RNG_SEED,
    );
    for player in &mut game.players {
        player.has_lost = losers.contains(&player.id.as_str());
    }
    game.status = GameStatus::Finished;
    game.play_order_chooser = Some(chooser.into());
    game
}

/// Records the current game as lost by `losers`, then plays on into the
/// next game when the match is not over.
pub(super) fn finish_current(state: &mut MatchState, losers: &[&str], chooser: &str) {
    let game_id = state.current_game().game_id.clone();
    assert!(state.record_game(&finished_game(&game_id, losers, chooser)));
}

fn start_next(state: &mut MatchState) {
    let chooser = state.next_chooser().expect("a chooser").clone();
    for player in [ALICE, BOB] {
        state
            .submit_deck(player, MatchDeck::default(), Format::Standard)
            .unwrap();
    }
    state
        .choose_play_or_draw(&chooser, PlayOrDraw::Play)
        .unwrap();
    let next_id = format!("game-{}", state.games.len() + 1);
    state.begin_game(next_id);
}

#[test]
fn a_new_match_is_in_its_first_game() {
    let state = two_seat_match(MatchLength::BestOfThree);

    assert_eq!(state.status(), MatchStatus::InGame);
    assert_eq!(state.current_game().game_id, FIRST_GAME);
}

#[test]
fn a_game_that_is_still_running_records_nothing() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    let mut game = finished_game(FIRST_GAME, &[BOB], ALICE);
    game.status = GameStatus::InProgress;

    assert!(!state.record_game(&game));
    assert_eq!(state.status(), MatchStatus::InGame);
}

#[test]
fn a_game_of_another_match_records_nothing() {
    let mut state = two_seat_match(MatchLength::BestOfThree);

    assert!(!state.record_game(&finished_game("other", &[BOB], ALICE)));
}

#[test]
fn a_recorded_game_is_not_counted_twice() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);

    assert!(!state.record_game(&finished_game(FIRST_GAME, &[BOB], ALICE)));
    assert_eq!(state.wins(ALICE), 1);
}

#[test]
fn after_game_one_the_players_sideboard_and_the_loser_chooses() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);

    assert_eq!(state.status(), MatchStatus::Sideboarding);
    assert_eq!(
        state.current_game().result,
        Some(GameResult::Won(ALICE.into()))
    );
    assert_eq!(state.next_chooser().map(String::as_str), Some(BOB));
}

#[test]
fn the_winner_of_the_last_game_cannot_choose() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);

    assert_eq!(
        state.choose_play_or_draw(ALICE, PlayOrDraw::Play),
        Err(MatchError::Illegal(NOT_THE_CHOOSER))
    );
}

#[test]
fn after_a_drawn_game_the_last_chooser_chooses_again() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[ALICE, BOB], ALICE);

    assert_eq!(state.current_game().result, Some(GameResult::Drawn));
    assert_eq!(state.next_chooser().map(String::as_str), Some(ALICE));
}

#[test]
fn choosing_play_puts_the_chooser_first_once_both_decks_are_in() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    state.choose_play_or_draw(BOB, PlayOrDraw::Play).unwrap();
    state
        .submit_deck(ALICE, MatchDeck::default(), Format::Standard)
        .unwrap();

    assert_eq!(state.next_first_player(), None);

    state
        .submit_deck(BOB, MatchDeck::default(), Format::Standard)
        .unwrap();

    assert_eq!(state.next_first_player().map(String::as_str), Some(BOB));
}

#[test]
fn choosing_draw_puts_the_opponent_first() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    for player in [ALICE, BOB] {
        state
            .submit_deck(player, MatchDeck::default(), Format::Standard)
            .unwrap();
    }
    state.choose_play_or_draw(BOB, PlayOrDraw::Draw).unwrap();

    assert_eq!(state.next_first_player().map(String::as_str), Some(ALICE));
}

#[test]
fn decks_cannot_change_while_a_game_runs() {
    let mut state = two_seat_match(MatchLength::BestOfThree);

    assert_eq!(
        state.submit_deck(ALICE, MatchDeck::default(), Format::Standard),
        Err(MatchError::Illegal(NOT_SIDEBOARDING))
    );
}

#[test]
fn beginning_the_next_game_clears_the_decks_and_the_choice() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    start_next(&mut state);

    assert_eq!(state.status(), MatchStatus::InGame);
    assert_eq!(state.games.len(), 2);
    assert_eq!(state.current_game().chooser.as_deref(), Some(BOB));
    assert_eq!(state.play_or_draw, None);
    assert!(state.seats.iter().all(|seat| !seat.deck_submitted));
}

#[test]
fn two_wins_take_a_best_of_three_match() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    start_next(&mut state);
    finish_current(&mut state, &[BOB], BOB);

    assert_eq!(state.status(), MatchStatus::Finished);
    assert_eq!(state.winner().map(String::as_str), Some(ALICE));
    assert_eq!(
        state.submit_deck(BOB, MatchDeck::default(), Format::Standard),
        Err(MatchError::Illegal(MATCH_IS_OVER))
    );
}

#[test]
fn a_one_one_match_goes_to_a_third_game() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    start_next(&mut state);
    finish_current(&mut state, &[ALICE], BOB);

    assert_eq!(state.status(), MatchStatus::Sideboarding);
    assert_eq!(state.next_chooser().map(String::as_str), Some(ALICE));

    start_next(&mut state);
    finish_current(&mut state, &[ALICE], ALICE);

    assert_eq!(state.winner().map(String::as_str), Some(BOB));
}

#[test]
fn a_match_with_even_wins_after_three_games_is_drawn() {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    start_next(&mut state);
    finish_current(&mut state, &[ALICE], BOB);
    start_next(&mut state);
    finish_current(&mut state, &[ALICE, BOB], ALICE);

    assert_eq!(state.outcome, Some(MatchOutcome::Drawn));
    assert_eq!(state.winner(), None);
}

#[test]
fn one_win_takes_a_best_of_one_match() {
    let mut state = two_seat_match(MatchLength::BestOfOne);
    finish_current(&mut state, &[ALICE], ALICE);

    assert_eq!(state.winner().map(String::as_str), Some(BOB));
}

#[test]
fn conceding_gives_the_match_to_the_opponent() {
    let mut state = two_seat_match(MatchLength::BestOfThree);

    state.concede(ALICE).unwrap();

    assert_eq!(
        state.outcome,
        Some(MatchOutcome::Won {
            winner: BOB.into(),
            conceded: true
        })
    );
    assert_eq!(state.concede(BOB), Err(MatchError::Illegal(MATCH_IS_OVER)));
}

#[test]
fn a_match_without_an_opponent_cannot_be_conceded() {
    let mut state = MatchState::new(
        "match",
        "Test",
        MatchLength::BestOfThree,
        seat(ALICE),
        FIRST_GAME,
        None,
    );

    assert_eq!(state.concede(ALICE), Err(MatchError::Illegal(NO_OPPONENT)));
}
