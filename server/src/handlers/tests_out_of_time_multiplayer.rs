use mtg_engine::game::state::{GameClock, GameState, GameStatus, Player, TimeBank, Timestamp};
use mtg_server_sdk::model::{ActionInput, PassPriorityAction};

use super::gameplay::{submit, Submission};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const CAROL: &str = "carol";
const RNG_SEED: u64 = 7;
const START_MILLIS: u64 = 500_000;
const TEN_MINUTES_MILLIS: u64 = 600_000;

fn at(millis_after_start: u64) -> Timestamp {
    Timestamp::from_millis(START_MILLIS + millis_after_start)
}

fn pass() -> ActionInput {
    ActionInput::PassPriority(PassPriorityAction {})
}

/// A three-player game whose clock runs for Alice, who holds priority.
fn three_player_game() -> GameState {
    let mut state = GameState::new(
        "game3",
        "Three Players",
        vec![
            Player::new(ALICE, "Alice"),
            Player::new(BOB, "Bob"),
            Player::new(CAROL, "Carol"),
        ],
        RNG_SEED,
    );
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.timing.clock = Some(GameClock::new(TimeBank::Ten));
    state.charge_clock(at(0));
    state
}

// CR 104.3a, 800.4a: Alice loses on time and leaves the game, and the other
// two players play on. Bob's request still waits to be applied.
#[test]
fn another_players_loss_on_time_leaves_the_request_to_apply_next() {
    let mut state = three_player_game();
    let late = at(TEN_MINUTES_MILLIS);

    let submission = submit(&mut state, BOB, &pass(), false, late).expect("the loss applies");

    let Submission::OtherPlayerOutOfTime(loss) = submission else {
        panic!("Alice ran out of time, and the game goes on");
    };
    assert_eq!(loss.player_id, ALICE);
    assert_eq!(state.status, GameStatus::InProgress);
    assert!(state
        .get_player(ALICE)
        .is_some_and(|player| player.has_lost));

    let next = state.player_to_act().cloned().expect("someone acts next");
    let applied = submit(&mut state, &next, &pass(), false, late).expect("the pass applies");
    assert!(matches!(applied, Submission::Applied(_)));
}

#[test]
fn the_player_who_ran_out_of_time_has_the_request_refused() {
    let mut state = three_player_game();

    let submission =
        submit(&mut state, ALICE, &pass(), false, at(TEN_MINUTES_MILLIS)).expect("the loss");

    assert!(matches!(submission, Submission::OutOfTime(_)));
    assert_eq!(state.status, GameStatus::InProgress);
}

#[test]
fn a_loss_on_time_that_ends_the_game_refuses_the_request() {
    let mut state = three_player_game();
    let late = at(TEN_MINUTES_MILLIS);
    submit(&mut state, BOB, &pass(), false, late).expect("Alice loses");
    let runner = state.player_to_act().cloned().expect("someone acts next");
    let other = [BOB, CAROL]
        .into_iter()
        .find(|id| *id != runner)
        .expect("a second player");

    let submission = submit(
        &mut state,
        other,
        &pass(),
        false,
        at(TEN_MINUTES_MILLIS * 2),
    )
    .expect("the loss applies");

    assert!(matches!(submission, Submission::OutOfTime(_)));
    assert_eq!(state.status, GameStatus::Finished);
}
