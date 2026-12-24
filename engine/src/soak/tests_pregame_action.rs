use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::matchup::{new_lobby, Matchup, FIRST_SEAT, SECOND_SEAT};
use super::pregame::{action_for, step};
use super::{Deck, Style};
use crate::action::GameAction;
use crate::game::state::{GameState, GameStatus};

const GAME_SEED: u64 = 31;
const HEURISTIC_SEED: u64 = 8;
/// More pregame actions than two seats with two mulligans each take.
const MAX_PREGAME_ACTIONS: usize = 40;

/// A lobby of two seats that are both ready, so the game waits for the
/// choice of who plays first.
fn ready_game() -> GameState {
    let matchup = Matchup {
        first: Deck::RubyStorm,
        second: Deck::EsperGoryos,
    };
    let mut state = new_lobby(matchup, GAME_SEED, Style::Classic).state;
    let mut rng = ChaCha8Rng::seed_from_u64(HEURISTIC_SEED);
    while state.status == GameStatus::WaitingForPlayers {
        step(&mut rng, &mut state).expect("a seat readies");
    }
    state
}

fn rng() -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(HEURISTIC_SEED)
}

#[test]
fn the_chooser_takes_the_first_turn_and_the_other_seat_waits() {
    let state = ready_game();
    let chooser = state.play_order_chooser.clone().expect("a chooser");
    let other = [FIRST_SEAT, SECOND_SEAT]
        .into_iter()
        .find(|seat| *seat != chooser)
        .expect("the other seat");

    let chosen = action_for(&mut rng(), &state, &chooser);
    let waiting = action_for(&mut rng(), &state, other);

    assert!(
        matches!(&chosen, Some(GameAction::ChooseFirstPlayer { first_player_id }) if *first_player_id == chooser),
        "{chosen:?}"
    );
    assert!(waiting.is_none(), "{waiting:?}");
}

/// The actions of `action_for`, applied seat by seat in the order `step`
/// picks seats, take the same mulligans and keep the same hands.
#[test]
fn the_actions_keep_the_hands_that_the_soak_step_keeps() {
    let mut stepped = ready_game();
    let chooser = stepped.play_order_chooser.clone().expect("a chooser");
    GameAction::ChooseFirstPlayer {
        first_player_id: chooser.clone(),
    }
    .apply(&mut stepped, &chooser)
    .expect("the chooser picks");
    let mut by_action = stepped.clone();

    let mut step_rng = rng();
    while stepped.status == GameStatus::ResolvingMulligans {
        step(&mut step_rng, &mut stepped).expect("a seat mulligans or keeps");
    }
    let mut action_rng = rng();
    for _ in 0..MAX_PREGAME_ACTIONS {
        if by_action.status != GameStatus::ResolvingMulligans {
            break;
        }
        let seat = by_action
            .living_turn_order
            .iter()
            .find(|seat| action_for(&mut rng(), &by_action, seat).is_some())
            .cloned()
            .expect("a seat has not kept");
        let action = action_for(&mut action_rng, &by_action, &seat).expect("an action");
        assert!(
            matches!(action, GameAction::Mulligan | GameAction::KeepHand { .. }),
            "{action:?}"
        );
        action
            .apply(&mut by_action, &seat)
            .expect("the action applies");
    }

    assert_eq!(by_action.status, GameStatus::InProgress);
    for seat in [FIRST_SEAT, SECOND_SEAT] {
        assert_eq!(
            by_action.player_zones[seat].hand,
            stepped.player_zones[seat].hand
        );
        assert_eq!(
            by_action
                .get_player(seat)
                .expect("the seat")
                .pregame
                .mulligan_count,
            stepped
                .get_player(seat)
                .expect("the seat")
                .pregame
                .mulligan_count
        );
    }
}

#[test]
fn a_seat_that_kept_and_a_finished_game_have_no_action() {
    let mut state = ready_game();
    let mut step_rng = rng();
    while state.status != GameStatus::InProgress {
        step(&mut step_rng, &mut state).expect("the pregame goes on");
    }
    while step(&mut step_rng, &mut state)
        .expect("an opening hand permanent")
        .is_some()
    {}

    for seat in [FIRST_SEAT, SECOND_SEAT] {
        assert!(action_for(&mut rng(), &state, seat).is_none());
    }
    state.status = GameStatus::Finished;
    assert!(action_for(&mut rng(), &state, FIRST_SEAT).is_none());
}
