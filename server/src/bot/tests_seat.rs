use std::collections::BTreeMap;

use mtg_engine::game::state::GameStatus;
use mtg_engine::soak::Deck;

use super::seat::{bot_player, waits_on};
use super::tests_support::{
    Counting, FailingPolicy, RowHashPolicy, Table, UnlistedPolicy, BOT, HUMAN,
};

/// The bot is restarted each time the game has this many more actions.
const ACTIONS_BETWEEN_RESTARTS: usize = 40;
/// A limit low enough for the bot to reach in most of its turns.
const POLICY_DECISIONS_PER_TURN: u32 = 3;

fn table() -> Table {
    Table::new(Deck::BorosEnergy, Deck::RubyStorm)
}

#[test]
fn a_game_against_a_stub_policy_plays_to_its_end() {
    let mut table = table();
    let policy = Counting::new(RowHashPolicy);

    let finished = table.play(Some(&policy));

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert_eq!(table.state.status, GameStatus::Finished);
    assert!(table.tally.policy > 0, "{:?}", table.tally);
    assert!(table.tally.pregame > 0, "{:?}", table.tally);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
    assert_eq!(table.tally.last_resort, 0, "{:?}", table.tally);
    assert!(policy.rows() >= table.tally.policy);
}

#[test]
fn the_purposeful_bot_plays_when_the_policy_fails() {
    let mut table = table();

    let finished = table.play(Some(&FailingPolicy));

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert!(table.tally.fallback > 0, "{:?}", table.tally);
    assert_eq!(table.tally.policy, 0, "{:?}", table.tally);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
    assert_eq!(table.tally.last_resort, 0, "{:?}", table.tally);
}

#[test]
fn the_purposeful_bot_plays_when_the_policy_names_an_unlisted_candidate() {
    let mut table = table();
    let policy = Counting::new(UnlistedPolicy);

    let finished = table.play(Some(&policy));

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert!(policy.rows() > 0);
    assert!(table.tally.fallback > 0, "{:?}", table.tally);
    assert_eq!(table.tally.policy, 0, "{:?}", table.tally);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
}

#[test]
fn the_bot_takes_no_action_while_the_game_waits_on_the_person() {
    let mut table = table();
    let started = table.play_while(Some(&RowHashPolicy), |table| {
        table.state.status != GameStatus::InProgress || waits_on(&table.state, BOT)
    });
    assert!(!started, "the game ended before it waited on the person");
    let before = table.state.action_count;

    let decided = table.bot_decides(Some(&RowHashPolicy));

    assert_eq!(decided, None);
    assert_eq!(table.state.action_count, before);
    assert!(!waits_on(&table.state, BOT));
}

#[test]
fn the_seat_the_server_plays_is_the_one_marked_as_a_bot() {
    let table = table();

    let bot = bot_player(&table.state).expect("the game has a bot seat");

    assert_eq!(bot.id, BOT);
    assert!(!table.state.get_player(HUMAN).expect("the person").bot);
}

#[test]
fn the_mulligan_heuristic_plays_the_bot_before_the_first_turn() {
    let mut table = table();

    table.play_while(Some(&RowHashPolicy), |table| {
        table.state.status != GameStatus::InProgress
    });

    assert_eq!(table.state.status, GameStatus::InProgress);
    assert!(table.tally.pregame > 0, "{:?}", table.tally);
    assert_eq!(table.tally.policy, 0, "{:?}", table.tally);
    assert_eq!(table.tally.fallback, 0, "{:?}", table.tally);
}

#[test]
fn the_purposeful_bot_plays_the_rest_of_a_turn_once_the_policy_used_its_decisions() {
    let mut table = table();
    table.bot.limit_policy_decisions(POLICY_DECISIONS_PER_TURN);
    let mut by_turn: BTreeMap<u32, (u32, u32)> = BTreeMap::new();

    let finished = table.play_while(Some(&RowHashPolicy), |table| {
        let turn = table.state.turn_number;
        let tally = table.tally;
        let (from_policy, from_fallback) = by_turn.entry(turn).or_insert((0, 0));
        *from_policy = u32::try_from(tally.policy + tally.forced).expect("few decisions");
        *from_fallback = u32::try_from(tally.fallback).expect("few decisions");
        true
    });

    assert!(
        finished,
        "the game stopped at turn {}",
        table.state.turn_number
    );
    assert!(table.tally.fallback > 0, "{:?}", table.tally);
    assert_eq!(table.tally.refused, 0, "{:?}", table.tally);
    let mut before = 0;
    for (turn, (from_policy, _)) in &by_turn {
        // The tally of a turn is read before its last decision, which the
        // next turn's first reading then includes.
        assert!(
            from_policy - before <= POLICY_DECISIONS_PER_TURN + 1,
            "turn {turn} took {} policy decisions",
            from_policy - before
        );
        before = *from_policy;
    }
}

/// A seat that reads the log after a restart has seen what the seat that
/// watched the whole game saw, so the policy gets the same rows and the two
/// games take the same actions.
#[test]
fn a_restarted_seat_decides_like_the_seat_that_saw_the_whole_game() {
    let mut watched = table();
    assert!(watched.play(Some(&RowHashPolicy)));

    let mut restarted = table();
    let mut next_restart = ACTIONS_BETWEEN_RESTARTS;
    let mut restarts = 0;
    loop {
        let ended = restarted.play_while(Some(&RowHashPolicy), |table| {
            table.logged_count() < next_restart
        });
        if ended {
            break;
        }
        restarted.restart_bot();
        restarts += 1;
        next_restart += ACTIONS_BETWEEN_RESTARTS;
    }

    assert!(restarts > 1, "the game had {restarts} restarts");
    assert_eq!(restarted.logged_actions(), watched.logged_actions());
    assert_eq!(restarted.tally.fallback, watched.tally.fallback);
}
