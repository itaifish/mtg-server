use super::tests::{finish_current, two_seat_match, ALICE, BOB};
use super::{MatchDeck, MatchLength, MatchState, PlayOrDraw};
use crate::deck::format::Format;

const SECOND_GAME: &str = "game-2";
const ONE_WIN: usize = 1;

fn play_on_to_game_two(state: &mut MatchState) {
    let chooser = state.next_chooser().expect("a chooser").clone();
    for player in [ALICE, BOB] {
        state
            .submit_deck(player, MatchDeck::default(), Format::Standard)
            .unwrap();
    }
    state
        .choose_play_or_draw(&chooser, PlayOrDraw::Play)
        .unwrap();
    state.begin_game(SECOND_GAME);
}

/// Alice wins game 1, then concedes the match in game 2. Conceding the
/// match concedes game 2 first, so Bob wins it.
fn alice_concedes_in_game_two() -> MatchState {
    let mut state = two_seat_match(MatchLength::BestOfThree);
    finish_current(&mut state, &[BOB], ALICE);
    play_on_to_game_two(&mut state);
    finish_current(&mut state, &[ALICE], BOB);
    state.concede(ALICE).unwrap();
    state
}

// CR 104.3a
#[test]
fn a_match_conceded_in_game_two_names_the_player_who_conceded() {
    let state = alice_concedes_in_game_two();

    assert_eq!(state.winner().map(String::as_str), Some(BOB));
    assert_eq!(state.conceded_by().map(String::as_str), Some(ALICE));
}

#[test]
fn a_match_conceded_in_game_two_counts_the_game_the_concession_lost() {
    let state = alice_concedes_in_game_two();

    assert_eq!(state.wins(ALICE), ONE_WIN);
    assert_eq!(state.wins(BOB), ONE_WIN);
    assert!(state.games.iter().all(|game| game.result.is_some()));
}

#[test]
fn a_match_won_on_games_has_no_concession() {
    let mut state = two_seat_match(MatchLength::BestOfOne);
    finish_current(&mut state, &[ALICE], ALICE);

    assert_eq!(state.winner().map(String::as_str), Some(BOB));
    assert_eq!(state.conceded_by(), None);
}
