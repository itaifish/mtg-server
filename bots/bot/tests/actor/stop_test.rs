use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use mtg_bot::actor::ActorSummary;
use mtg_bot::policy::{Act, Policy, PolicyError, RowOutcome, Selection};
use mtg_bot::schedule::ActorMode;
use mtg_bot::spot::StopFlag;
use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::CandidateIndex;
use tempfile::TempDir;

use crate::support::{actor, checkpoint, dir_store, settings, shard_episodes, SharedOutput};

const IN_FLIGHT: usize = 3;
const MANY_GAMES: u64 = 1_000;
const CALLS_BEFORE_STOP: usize = 40;
const SIGNAL_AFTER: Duration = Duration::from_secs(2);
/// The finished count follows the started count in the summary line.
const FINISHED_MARKER: &str = " games started, ";
const STARTED_MARKER: &str = "actor stopped: ";
const TERMINATE: &str = "-TERM";

/// Takes the candidate each row's uniform falls in, and asks the actor to
/// stop after a number of calls, as a SIGTERM would.
pub struct StopAfter {
    calls: usize,
    stop_at: usize,
    stop: StopFlag,
}

impl StopAfter {
    pub fn new(stop_at: usize, stop: StopFlag) -> Self {
        Self {
            calls: 0,
            stop_at,
            stop,
        }
    }
}

impl Policy for StopAfter {
    fn act(
        &mut self,
        _checkpoint: &CheckpointId,
        rows: &[ObsRow],
        selection: &Selection,
    ) -> Result<Vec<RowOutcome>, PolicyError> {
        self.calls += 1;
        if self.calls == self.stop_at {
            self.stop.request();
        }
        Ok(rows
            .iter()
            .enumerate()
            .map(|(row, observation)| {
                let count = observation.candidates().len();
                let uniform = match selection {
                    Selection::Sample(uniforms) => uniforms[row],
                    Selection::Greedy => 0.0,
                };
                let action = ((uniform * count as f64) as usize).min(count - 1);
                Ok(Act {
                    action: CandidateIndex(u16::try_from(action).expect("few candidates")),
                    logp: -(count as f32).ln(),
                    value: 0.0,
                })
            })
            .collect())
    }
}

fn stopped_run(drain: Duration) -> (ActorSummary, TempDir) {
    let dir = TempDir::new().expect("a temporary directory");
    let stop = StopFlag::default();
    let policy = StopAfter {
        calls: 0,
        stop_at: CALLS_BEFORE_STOP,
        stop: stop.clone(),
    };
    let mut settings = settings(IN_FLIGHT, MANY_GAMES);
    settings.drain = drain;
    let summary = actor(
        ActorMode::SelfPlay { past_share: 0.0 },
        policy,
        Some(checkpoint(1)),
        dir_store(dir.path()),
        settings,
        stop,
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    (summary, dir)
}

fn episode_count(dir: &TempDir) -> u64 {
    shard_episodes(dir.path())
        .iter()
        .map(|(_, shard)| shard.len() as u64)
        .sum()
}

#[test]
fn a_stop_finishes_the_games_in_flight_and_flushes_them() {
    let (summary, dir) = stopped_run(Duration::from_secs(600));
    assert!(summary.games_started < MANY_GAMES, "{summary:?}");
    assert_eq!(summary.cut_off, 0, "{summary:?}");
    assert_eq!(summary.games_finished, summary.games_started, "{summary:?}");
    assert_eq!(episode_count(&dir), 2 * summary.games_finished);
}

#[test]
fn a_stop_with_no_drain_time_drops_the_unfinished_games_and_keeps_the_rest() {
    let (summary, dir) = stopped_run(Duration::ZERO);
    assert!(summary.cut_off > 0, "{summary:?}");
    assert_eq!(
        summary.games_finished + summary.cut_off,
        summary.games_started,
        "{summary:?}"
    );
    assert_eq!(episode_count(&dir), 2 * summary.games_finished);
}

fn count_after(log: &str, marker: &str) -> u64 {
    let summary = &log[log
        .find(STARTED_MARKER)
        .expect("the actor logs its summary")..];
    let start = summary.find(marker).expect("the summary has the marker") + marker.len();
    summary[start..]
        .split(|character: char| !character.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
        .expect("a count follows the marker")
}

#[test]
fn a_terminate_signal_makes_the_binary_finish_its_games_flush_and_exit_cleanly() {
    let dir = TempDir::new().expect("a temporary directory");
    let child = Command::new(env!("CARGO_BIN_EXE_mtg-bot"))
        .args([
            "actor",
            "--policy",
            "purposeful",
            "--run-id",
            "signal-run",
            "--actor-id",
            "signal-actor",
            "--games-per-proc",
            "2",
            "--shard-seconds",
            "3600",
            "--drain-seconds",
            "300",
            "--no-imds",
        ])
        .arg("--data-dir")
        .arg(dir.path())
        .env("RUST_LOG", "mtg_bot=info")
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the actor starts");
    sleep(SIGNAL_AFTER);
    let status = Command::new("kill")
        .args([TERMINATE, &child.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(status.success());
    let output = child.wait_with_output().expect("the actor exits");
    let log = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{log}");
    let started = count_after(&log, STARTED_MARKER);
    let finished = count_after(&log, FINISHED_MARKER);
    assert_eq!(started, 2, "{log}");
    assert_eq!(episode_count(&dir), 2 * finished, "{log}");
}
