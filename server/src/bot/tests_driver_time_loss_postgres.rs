//! The bot loses a game with a clock when a decision of it takes longer than
//! the time it has left. Run these like the tests in
//! `tests_driver_postgres.rs`.

use std::sync::Arc;
use std::thread;
use std::time::Duration;

use mtg_bots_contract::tensors::ObsRow;
use mtg_engine::action::GameAction;
use mtg_engine::game::state::GameStatus;
use mtg_engine::replay::{has_started, replay};
use mtg_server_sdk::error::SubmitActionError;
use mtg_server_sdk::input::CreateGameInput;
use mtg_server_sdk::model::TimeBank;
use mtg_server_sdk::output::CreateGameOutput;
use mtg_server_sdk::server::request::extension::Extension;
use tokio::sync::oneshot;
use tokio::time::sleep;

use super::availability::BotOpponent;
use super::driver::BotDrivers;
use super::policy::{PolicyError, SeatPolicy};
use super::seat::{bot_player, waits_on};
use super::tests_support::RowHashPolicy;
use super::tests_support_postgres::{
    create_input, drivers, kick_after_a_read, seeds, store, stored, Person,
};
use crate::handler_helpers::{mutate_game, Commit};
use crate::handlers::create_game;
use crate::store::{GameStore, StoredGame};

/// The time the bot has for the whole game. Each test waits this long once.
const BOT_BANK_MILLIS: u64 = 2_000;
const MARGIN_MILLIS: u64 = 100;
const PAST_THE_BOT_BANK: Duration = Duration::from_millis(BOT_BANK_MILLIS + MARGIN_MILLIS);
/// More decisions of the person than the bot's bank lasts.
const MAX_HUMAN_DECISIONS: usize = 500;
const SLOT_TAKEN_MESSAGE: &str = "the test waits for the slot";
const SLOT_FREED_MESSAGE: &str = "the test frees the slot";

/// Thinks about every decision for longer than the bot's whole bank, so the
/// bot has no time left after the first decision the policy takes. On a slow
/// machine the bot's earlier decisions can use up the bank first, and the
/// bot loses the same way.
struct SlowPolicy;

impl SeatPolicy for SlowPolicy {
    fn choose(&self, row: &ObsRow, uniform: f64) -> Result<usize, PolicyError> {
        thread::sleep(PAST_THE_BOT_BANK);
        RowHashPolicy.choose(row, uniform)
    }
}

/// Creates a game against the bot with a clock, then leaves the bot
/// `BOT_BANK_MILLIS` of its bank. The shortest bank the lobby offers is ten
/// minutes, so the test shortens the bot's time before the game starts.
async fn game_with_a_short_bot_bank(
    store: &Arc<GameStore>,
    bots: &Arc<BotDrivers>,
) -> CreateGameOutput {
    let created = create_game(
        CreateGameInput {
            time_bank: Some(TimeBank::TenMinutes),
            ..create_input(None)
        },
        Extension(Arc::clone(store)),
        Extension(seeds()),
        Extension(Arc::clone(bots)),
    )
    .await
    .unwrap_or_else(|_| panic!("the game is created"));
    bots.settled(&created.game_id).await;
    mutate_game::<_, SubmitActionError, _>(store, &created.game_id, |game| {
        assert!(!has_started(game.state.status), "the clock already runs");
        let bot_id = bot_player(&game.state).expect("a bot seat").id.clone();
        let clock = game.state.timing.clock.as_mut().expect("a clock");
        clock.remaining_millis.insert(bot_id, BOT_BANK_MILLIS);
        Ok(((), Commit::Save))
    })
    .await
    .unwrap_or_else(|_| panic!("the bot's bank is saved"));
    created
}

async fn assert_the_bot_lost_on_time(store: &GameStore, finished: &StoredGame) {
    let state = &finished.state;
    let bot = bot_player(state).expect("a bot seat");
    assert_eq!(state.status, GameStatus::Finished);
    assert!(bot.has_lost, "the bot did not lose");
    let clock = state.timing.clock.as_ref().expect("a clock");
    assert_eq!(clock.timed_out.as_ref(), Some(&bot.id));

    let log = store
        .game_log(&state.game_id)
        .await
        .expect("read the log")
        .expect("a started game has a log");
    let last = log.actions.last().expect("the log has an action");
    assert_eq!(last.player_id, bot.id);
    assert!(matches!(last.action.action, GameAction::LoseOnTime));
    let replayed = replay(&log).expect("the log replays");
    assert_eq!(
        serde_json::to_value(&replayed).expect("the replayed game serializes"),
        serde_json::to_value(state).expect("the stored game serializes")
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_bot_loses_on_time_when_its_policy_thinks_past_its_bank() {
    let store = store().await;
    let bots = BotDrivers::new(BotOpponent::Available(Arc::new(SlowPolicy)), seeds());
    let created = game_with_a_short_bot_bank(&store, &bots).await;
    let game_id = created.game_id.as_str();

    let mut person = Person::new(&created.player_id);
    let mut decisions = 0;
    let finished = loop {
        bots.settled(game_id).await;
        let game = stored(&store, game_id).await;
        if game.state.status == GameStatus::Finished {
            break game;
        }
        assert!(
            decisions < MAX_HUMAN_DECISIONS,
            "the bot never ran out of time"
        );
        decisions += 1;
        if !person.decide(&store, &bots, game_id).await {
            kick_after_a_read(&store, &bots, &game.state);
        }
    };

    assert_the_bot_lost_on_time(&store, &finished).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_bot_loses_on_time_when_its_decision_waits_past_its_bank_for_a_slot() {
    let store = store().await;
    let bots = drivers();
    let created = game_with_a_short_bot_bank(&store, &bots).await;
    let game_id = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);
    // The clock runs once the game has started, and the bot's task has
    // ended, so no decision of this game holds the slot.
    while !has_started(stored(&store, game_id).await.state.status) {
        assert!(person.decide(&store, &bots, game_id).await);
    }

    let (taken, is_taken) = oneshot::channel();
    let (free, freed) = oneshot::channel::<()>();
    let slots = bots.decision_slots();
    let other_game = tokio::spawn(async move {
        slots
            .run(move || {
                taken.send(()).expect(SLOT_TAKEN_MESSAGE);
                freed.blocking_recv().expect(SLOT_FREED_MESSAGE);
            })
            .await
    });
    is_taken.await.expect(SLOT_TAKEN_MESSAGE);
    let waiting = loop {
        let game = stored(&store, game_id).await;
        assert_ne!(game.state.status, GameStatus::Finished);
        let bot_id = bot_player(&game.state).expect("a bot seat").id.clone();
        if waits_on(&game.state, &bot_id) {
            break game;
        }
        assert!(
            person.decide_ahead_of_the_bot(&store, &bots, game_id).await,
            "the game waits on nobody"
        );
    };
    sleep(PAST_THE_BOT_BANK).await;
    let unplayed = stored(&store, game_id).await;
    assert_eq!(unplayed.state.action_count, waiting.state.action_count);

    free.send(()).expect(SLOT_FREED_MESSAGE);
    other_game
        .await
        .expect("the other game's task ends")
        .expect("the other game's decision ends");
    bots.settled(game_id).await;

    let finished = stored(&store, game_id).await;
    assert_the_bot_lost_on_time(&store, &finished).await;
}
