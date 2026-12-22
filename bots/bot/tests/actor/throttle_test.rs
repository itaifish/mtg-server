use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use mtg_bot::store::{DirStore, StoreError};
use mtg_bot::throttle::{
    Backlog, Consumed, CursorError, LearnerCursor, StoreCursor, Throttle, ThrottleSettings,
};
use tempfile::TempDir;

use crate::stop_test::StopAfter;
use crate::support::{actor, checkpoint, dir_store, settings, SharedOutput};

const LIMIT: u64 = 100;
const SHARD_ROWS: u64 = 60;
const GAME_ROWS: u64 = 30;
const POLL: Duration = Duration::from_secs(5);
const STEP: Duration = Duration::from_secs(2);
const IN_FLIGHT: usize = 3;
const MANY_GAMES: u64 = 1_000;
const FEW_GAMES: u64 = 8;
const KEEPS_UP_LIMIT: u64 = 1_000_000;
const READS_BEFORE_STOP: usize = 200;
const RUN_ID: &str = "throttle-run";
const ACTOR_ID: &str = "actor-a";
const CHECKPOINT_ID: &str = "throttle-run-u00000003";
/// These tests count a game in flight by its decisions until one finishes.
const NO_PRIOR: u64 = 0;

/// A cursor the test moves by hand. `None` is a learner with no cursor yet,
/// and `failing` makes every read fail.
#[derive(Clone, Default)]
struct HandCursor {
    consumed: Arc<Mutex<Option<Consumed>>>,
    failing: Arc<Mutex<bool>>,
}

impl HandCursor {
    fn consume(&self, ranges: Consumed) {
        *self.consumed.lock().expect("the lock") = Some(ranges);
    }

    fn fail(&self) {
        *self.failing.lock().expect("the lock") = true;
    }
}

impl LearnerCursor for HandCursor {
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError> {
        if *self.failing.lock().expect("the lock") {
            return Err(CursorError::Store(StoreError::Get {
                key: "cursor.json".to_owned(),
                message: "unavailable".to_owned(),
            }));
        }
        Ok(self.consumed.lock().expect("the lock").clone())
    }
}

/// A learner that has read none of this actor's shards and asks the actor
/// to stop after `reads` reads, as a SIGTERM would.
struct StoppingCursor {
    reads: usize,
    stop: StopFlag,
}

impl LearnerCursor for StoppingCursor {
    fn consumed(&mut self) -> Result<Option<Consumed>, CursorError> {
        self.reads = self.reads.saturating_sub(1);
        if self.reads == 0 {
            self.stop.request();
        }
        Ok(Some(vec![]))
    }
}

fn throttle(cursor: &HandCursor, poll: Duration) -> Throttle {
    Throttle::new(
        ThrottleSettings {
            max_unread_rows: LIMIT,
            poll,
            expected_game_rows: NO_PRIOR,
            prior_games: NO_PRIOR,
        },
        Box::new(cursor.clone()),
    )
}

#[test]
fn the_actor_pauses_past_the_limit_and_resumes_when_the_learner_reads() {
    let cursor = HandCursor::default();
    let mut throttle = throttle(&cursor, POLL);
    let start = Instant::now();
    throttle.wrote(1, SHARD_ROWS);
    assert!(
        throttle.allows(start, 0, &[]),
        "60 rows are under the limit"
    );
    throttle.wrote(2, SHARD_ROWS);
    assert!(
        !throttle.allows(start + STEP, 0, &[]),
        "120 rows pass the limit"
    );

    cursor.consume(vec![(1, 1)]);
    assert!(
        !throttle.allows(start + STEP + STEP, 0, &[]),
        "the cursor is read once per poll"
    );
    assert!(
        throttle.allows(start + POLL + STEP, 0, &[]),
        "60 rows are left"
    );
    let backlog = throttle.take(start + POLL + STEP);
    assert_eq!(
        backlog,
        Backlog {
            unread_shards: 1,
            unread_rows: SHARD_ROWS,
            pending_rows: 0,
            paused: POLL,
        }
    );
    assert_eq!(throttle.take(start + POLL + STEP).paused, Duration::ZERO);
}

#[test]
fn rows_still_to_come_count_toward_the_limit() {
    let cursor = HandCursor::default();
    let mut throttle = throttle(&cursor, POLL);
    let start = Instant::now();
    throttle.wrote(1, SHARD_ROWS);
    assert!(throttle.allows(start, LIMIT - SHARD_ROWS, &[]));
    assert!(!throttle.allows(start, LIMIT - SHARD_ROWS + 1, &[]));
    assert_eq!(throttle.take(start).pending_rows, LIMIT - SHARD_ROWS + 1);
}

/// A game in flight counts as at least the mean rows of a finished game, so
/// games just started reserve the rows they will write.
#[test]
fn a_game_in_flight_counts_as_a_finished_games_mean_rows() {
    let cursor = HandCursor::default();
    let mut throttle = throttle(&cursor, POLL);
    let start = Instant::now();
    assert!(
        throttle.allows(start, 0, &[1, 1, 1]),
        "no game finished yet"
    );
    throttle.finished(GAME_ROWS);
    throttle.finished(GAME_ROWS + 2);
    assert!(throttle.allows(start, 0, &[1, GAME_ROWS + 10]));
    assert_eq!(throttle.take(start).pending_rows, 2 * GAME_ROWS + 11);
    assert!(!throttle.allows(start, 0, &[1, 1, GAME_ROWS + 10]));
}

#[test]
fn a_pause_still_running_counts_toward_each_window() {
    let cursor = HandCursor::default();
    let mut throttle = throttle(&cursor, POLL);
    let start = Instant::now();
    throttle.wrote(1, LIMIT + 1);
    assert!(!throttle.allows(start, 0, &[]));
    assert_eq!(throttle.take(start + STEP).paused, STEP);
    assert_eq!(throttle.take(start + STEP + STEP).paused, STEP);
}

#[test]
fn a_failed_cursor_read_keeps_the_last_count() {
    let cursor = HandCursor::default();
    let mut throttle = throttle(&cursor, Duration::ZERO);
    let start = Instant::now();
    throttle.wrote(1, LIMIT + 1);
    cursor.fail();
    assert!(!throttle.allows(start, 0, &[]));
    assert_eq!(throttle.take(start).unread_rows, LIMIT + 1);
}

#[test]
fn the_store_cursor_reads_the_latest_checkpoint_cursor_for_this_actor() {
    let dir = TempDir::new().expect("a temporary directory");
    let checkpoints = dir.path().join("runs").join(RUN_ID).join("checkpoints");
    let published = checkpoints.join(CHECKPOINT_ID);
    fs::create_dir_all(&published).expect("the checkpoint directory");
    let store = || Box::new(DirStore::new(dir.path()));
    let mut cursor = StoreCursor::new(store(), RUN_ID, ACTOR_ID);
    assert!(
        cursor.consumed().expect("a read").is_none(),
        "no latest.json"
    );

    fs::write(
        checkpoints.join("latest.json"),
        format!(r#"{{"checkpoint_id": "{CHECKPOINT_ID}", "policy_version": 3}}"#),
    )
    .expect("latest.json");
    fs::write(
        published.join("cursor.json"),
        format!(r#"{{"actors": {{"{ACTOR_ID}": [[0, 4], [7, 7]], "actor-b": [[0, 9]]}}}}"#),
    )
    .expect("cursor.json");
    assert_eq!(
        cursor.consumed().expect("a read"),
        Some(vec![(0, 4), (7, 7)])
    );
    let mut other = StoreCursor::new(store(), RUN_ID, "actor-c");
    assert_eq!(other.consumed().expect("a read"), Some(vec![]));
}

/// A learner that reads nothing: the actor starts the games that fit before
/// its first shard passes the limit, finishes them, and starts no more.
#[test]
fn an_actor_behind_a_learner_that_reads_nothing_stops_starting_games() {
    let dir = TempDir::new().expect("a temporary directory");
    let stop = StopFlag::default();
    let policy = StopAfter::new(usize::MAX, stop.clone());
    let cursor = StoppingCursor {
        reads: READS_BEFORE_STOP,
        stop: stop.clone(),
    };
    let mut run = actor(
        ActorMode::SelfPlay { past_share: 0.0 },
        policy,
        Some(checkpoint(1)),
        dir_store(dir.path()),
        settings(IN_FLIGHT, MANY_GAMES),
        stop,
        SharedOutput::default(),
    );
    run.throttle = Some(Throttle::new(
        ThrottleSettings {
            max_unread_rows: 0,
            poll: Duration::ZERO,
            expected_game_rows: NO_PRIOR,
            prior_games: NO_PRIOR,
        },
        Box::new(cursor),
    ));
    let summary = run.run().expect("the actor runs");
    assert!(summary.shards >= 1, "{summary:?}");
    assert!(
        summary.games_started <= 2 * IN_FLIGHT as u64,
        "the actor kept starting games: {summary:?}"
    );
    assert_eq!(summary.games_finished, summary.games_started, "{summary:?}");
    assert_eq!(summary.cut_off, 0, "{summary:?}");
}

/// A learner that reads every shard: the throttle never holds a game back
/// once the limit covers the rows of the games in flight and of the open
/// shard, which these tests never close by age.
#[test]
fn an_actor_whose_learner_keeps_up_plays_every_game() {
    let dir = TempDir::new().expect("a temporary directory");
    let stop = StopFlag::default();
    let policy = StopAfter::new(usize::MAX, stop.clone());
    let mut run = actor(
        ActorMode::SelfPlay { past_share: 0.0 },
        policy,
        Some(checkpoint(1)),
        dir_store(dir.path()),
        settings(IN_FLIGHT, FEW_GAMES),
        stop,
        SharedOutput::default(),
    );
    let cursor = HandCursor::default();
    cursor.consume(vec![(0, u64::MAX)]);
    run.throttle = Some(Throttle::new(
        ThrottleSettings {
            max_unread_rows: KEEPS_UP_LIMIT,
            poll: Duration::ZERO,
            expected_game_rows: NO_PRIOR,
            prior_games: NO_PRIOR,
        },
        Box::new(cursor),
    ));
    let summary = run.run().expect("the actor runs");
    assert_eq!(summary.games_started, FEW_GAMES, "{summary:?}");
    assert_eq!(summary.games_finished, FEW_GAMES, "{summary:?}");
}
