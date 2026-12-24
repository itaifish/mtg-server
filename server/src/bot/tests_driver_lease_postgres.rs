//! Two servers share one store, and only one of them plays the bot's seat
//! at a time. Run these like the tests in `tests_driver_postgres.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, SystemTime};

use mtg_bots_contract::tensors::ObsRow;
use mtg_engine::action::LoggedAction;
use mtg_engine::game::state::{GameStatus, Timestamp};
use mtg_server_sdk::error::SubmitActionError;
use mtg_server_sdk::server::request::extension::Extension;
use tokio::time::{sleep, Instant};

use super::availability::BotOpponent;
use super::driver::{BotDrivers, BotGame};
use super::policy::{PolicyError, SeatPolicy};
use super::seat::{bot_player, waits_on, BotSeat};
use super::tests_support::{Counting, RowHashPolicy};
use super::tests_support_postgres::{create_input, kick_after_a_read, seeds, store, stored};
use crate::handler_helpers::{mutate_game, Commit};
use crate::handlers::create_game;
use crate::store::GameStore;

const PERSON_SEED: u64 = 11;
const PROBE_TASK: &str = "probe-task";
const PROBE_LEASE: Duration = Duration::from_secs(1);
/// Long enough for the first server to reach a decision of the policy.
const POLICY_WAIT: Duration = Duration::from_secs(60);
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Holds every decision of the policy until the test opens it, so the task
/// that asked keeps the game's lease meanwhile.
#[derive(Default)]
pub(super) struct HeldPolicy {
    asked: AtomicBool,
    open: Mutex<bool>,
    opened: Condvar,
}

impl HeldPolicy {
    pub(super) fn open(&self) {
        *self.open.lock().expect("gate lock") = true;
        self.opened.notify_all();
    }
}

impl SeatPolicy for HeldPolicy {
    fn choose(&self, row: &ObsRow, uniform: f64) -> Result<usize, PolicyError> {
        self.asked.store(true, Ordering::SeqCst);
        let open = self.open.lock().expect("gate lock");
        drop(
            self.opened
                .wait_while(open, |open| !*open)
                .expect("gate lock"),
        );
        RowHashPolicy.choose(row, uniform)
    }
}

/// Saves the person's decisions, kicking `bots` after each action, until a
/// task of `bots` waits on the policy.
pub(super) async fn play_until_the_policy_is_asked(
    store: &Arc<GameStore>,
    bots: &Arc<BotDrivers>,
    policy: &HeldPolicy,
    game_id: &str,
    person_id: &str,
) {
    let mut person = BotSeat::new(person_id, PERSON_SEED);
    let deadline = Instant::now() + POLICY_WAIT;
    while !policy.asked.load(Ordering::SeqCst) {
        assert!(Instant::now() < deadline, "the policy was never asked");
        if bots.plays(game_id) {
            sleep(POLL_INTERVAL).await;
            continue;
        }
        let game = stored(store, game_id).await;
        assert_ne!(game.state.status, GameStatus::Finished);
        let Some(decision) = person.decide(&game.state, None) else {
            kick_after_a_read(store, bots, &game.state);
            sleep(POLL_INTERVAL).await;
            continue;
        };
        for action in decision.actions {
            let logged = LoggedAction::at(person_id, action, Timestamp::from(SystemTime::now()));
            let saved = mutate_game::<_, SubmitActionError, _>(store, game_id, |game| {
                logged
                    .apply(&mut game.state)
                    .unwrap_or_else(|error| panic!("the person's action is legal: {error}"));
                Ok((
                    BotGame::of(&game.state),
                    Commit::SaveAction(Box::new(logged.clone())),
                ))
            })
            .await
            .unwrap_or_else(|_| panic!("the person's action is saved"));
            if let Some(saved) = saved {
                bots.kick(store, saved);
            }
        }
        person.accepted();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_second_server_does_not_play_a_game_that_the_first_one_plays() {
    let store = store().await;
    let held = Arc::new(HeldPolicy::default());
    let held_policy: Arc<dyn SeatPolicy> = Arc::clone(&held) as Arc<dyn SeatPolicy>;
    let first = BotDrivers::new(BotOpponent::Available(held_policy), seeds());
    let counting = Arc::new(Counting::new(RowHashPolicy));
    let counting_policy: Arc<dyn SeatPolicy> = Arc::clone(&counting) as Arc<dyn SeatPolicy>;
    let second = BotDrivers::new(BotOpponent::Available(counting_policy), seeds());
    let created = create_game(
        create_input(None),
        Extension(Arc::clone(&store)),
        Extension(seeds()),
        Extension(Arc::clone(&first)),
    )
    .await
    .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();

    play_until_the_policy_is_asked(&store, &first, &held, game_id, &created.player_id).await;
    let held_game = stored(&store, game_id).await;
    let bot_id = bot_player(&held_game.state).expect("a bot seat").id.clone();
    assert!(waits_on(&held_game.state, &bot_id));

    kick_after_a_read(&store, &second, &held_game.state);
    second.settled(game_id).await;
    held.open();
    first.settled(game_id).await;

    assert_eq!(counting.rows(), 0, "the second server asked its policy");
    let played = stored(&store, game_id).await;
    assert!(played.state.action_count > held_game.state.action_count);
    assert!(
        store
            .claim_bot_driver(game_id, PROBE_TASK, PROBE_LEASE)
            .await
            .expect("claim the game"),
        "the first server kept the lease after it stopped"
    );
}
