//! A real Postgres store, the bot's part of a server, and a person's side
//! of a game against the bot, for the tests of the bot's tasks.

use std::env;
use std::sync::Arc;
use std::time::SystemTime;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::game::state::{GameState, Timestamp};
use mtg_engine::soak::Deck;
use mtg_server_sdk::error::{CreateGameError, SubmitActionError};
use mtg_server_sdk::input::CreateGameInput;
use mtg_server_sdk::model::{Decklist, GameFormat, GameName, MatchLength, PlayerName, Sideboard};
use mtg_server_sdk::output::CreateGameOutput;
use mtg_server_sdk::server::request::extension::Extension;

use super::availability::BotOpponent;
use super::driver::{BotDrivers, BotGame};
use super::follow_trail::FollowTrail;
use super::seat::{bot_player, waits_on, BotSeat, Caught, LogRead};
use super::tests_support::{bot_input, client_deck, RowHashPolicy};
use crate::game_seed::GameSeed;
use crate::handler_helpers::{mutate_game, Commit};
use crate::handlers::create_game;
use crate::reconnect::Db;
use crate::store::{GameStore, StoredGame};

const DATABASE_URL_ENV_VAR: &str = "MTG_TEST_DATABASE_URL";
const MODERN: &str = "MODERN";
const GAME_NAME: &str = "Against the bot";
const PERSON_NAME: &str = "Person";
const GAME_SEED: &str = "7";
const HUMAN_SEED: u64 = 9;
/// More decisions of the person than a game between these decks takes.
pub(super) const MAX_HUMAN_DECISIONS: usize = 5_000;

pub(super) async fn store() -> Arc<GameStore> {
    let url = env::var(DATABASE_URL_ENV_VAR)
        .unwrap_or_else(|_| panic!("{DATABASE_URL_ENV_VAR} must be set"));
    let db = Db::connect_url(&url)
        .await
        .expect("connect to the test database");
    GameStore::new(db).await.expect("create the store")
}

pub(super) fn seeds() -> GameSeed {
    GameSeed::parse(Some(GAME_SEED)).expect("a pinned seed")
}

/// The bot's part of a server, with a stub for the trained policy.
pub(super) fn drivers() -> Arc<BotDrivers> {
    BotDrivers::new(BotOpponent::Available(Arc::new(RowHashPolicy)), seeds())
}

pub(super) fn create_input(match_length: Option<&str>) -> CreateGameInput {
    let (main, sideboard) = client_deck(Deck::BorosEnergy);
    CreateGameInput {
        format: GameFormat::try_from(MODERN).expect("a format"),
        game_name: GameName::try_from(GAME_NAME.to_string()).expect("a game name"),
        player_name: PlayerName::try_from(PERSON_NAME.to_string()).expect("a player name"),
        decklist: Decklist::try_from(main).expect("a decklist"),
        sideboard: Some(Sideboard::try_from(sideboard).expect("a sideboard")),
        time_bank: None,
        match_length: match_length.map(|length| MatchLength::try_from(length).expect("a length")),
        bot_opponent: Some(bot_input(Deck::RubyStorm)),
    }
}

pub(super) async fn create(
    store: &Arc<GameStore>,
    bots: &Arc<BotDrivers>,
    match_length: Option<&str>,
) -> Result<CreateGameOutput, CreateGameError> {
    create_game(
        create_input(match_length),
        Extension(Arc::clone(store)),
        Extension(seeds()),
        Extension(Arc::clone(bots)),
    )
    .await
}

pub(super) async fn stored(store: &GameStore, game_id: &str) -> StoredGame {
    store
        .get(game_id)
        .await
        .expect("read the game")
        .expect("the game exists")
}

/// Kicks the bot as a handler does after it read the game.
pub(super) fn kick_after_a_read(store: &Arc<GameStore>, bots: &Arc<BotDrivers>, state: &GameState) {
    if let Some(game) = BotGame::of(state) {
        bots.kick(store, game);
    }
}

/// How many actions of the bot the game's log holds.
pub(super) async fn bot_actions_logged(store: &GameStore, game_id: &str) -> usize {
    let game = stored(store, game_id).await;
    let bot_id = bot_player(&game.state).expect("a bot seat").id.clone();
    store
        .game_log(game_id)
        .await
        .expect("read the log")
        .map_or(0, |log| {
            log.actions
                .iter()
                .filter(|action| action.player_id == bot_id)
                .count()
        })
}

/// What a new seat follows when it reads the game's whole log.
pub(super) async fn rebuilt_trail(store: &GameStore, game_id: &str) -> FollowTrail {
    let game = stored(store, game_id).await;
    let bot_id = bot_player(&game.state).expect("a bot seat").id.clone();
    let log = store.game_log(game_id).await.expect("read the log");
    let mut seat = BotSeat::new(bot_id, HUMAN_SEED);
    assert_eq!(
        seat.follow(LogRead::FromStart(log.map(Box::new)), &game.state),
        Caught::Up
    );
    seat.trail().expect("the seat follows the game").clone()
}

/// Asserts that the seat followed every state of the game's log up to the
/// state with `action_count` actions, and no state the log does not hold.
pub(super) async fn assert_follows_up_to(
    store: &GameStore,
    game_id: &str,
    trail: &FollowTrail,
    action_count: u64,
) {
    let rebuilt = rebuilt_trail(store, game_id).await;
    assert!(rebuilt.followed.starts_with(&trail.followed));
    assert!(trail.followed.contains(&action_count));
}

/// The person's side of one game. The purposeful bot plays it through the
/// store, as `submit_action` would save each action.
pub(super) struct Person {
    player_id: String,
    seat: BotSeat,
}

impl Person {
    pub(super) fn new(player_id: &str) -> Self {
        Self {
            player_id: player_id.to_string(),
            seat: BotSeat::new(player_id, HUMAN_SEED),
        }
    }

    /// Saves one action of the person, and kicks the bot as `submit_action`
    /// does. Returns the game's action count after the action.
    pub(super) async fn save(
        &self,
        store: &Arc<GameStore>,
        bots: &Arc<BotDrivers>,
        game_id: &str,
        action: GameAction,
    ) -> u64 {
        let (saved, action_count) = self.save_unseen(store, game_id, action).await;
        if let Some(saved) = saved {
            bots.kick(store, saved);
        }
        action_count
    }

    /// Saves one action of the person and tells no bot. Returns the game to
    /// kick, if the action left one, and the game's action count after the
    /// action.
    async fn save_unseen(
        &self,
        store: &GameStore,
        game_id: &str,
        action: GameAction,
    ) -> (Option<BotGame>, u64) {
        let logged = LoggedAction::at(
            self.player_id.as_str(),
            action,
            Timestamp::from(SystemTime::now()),
        );
        mutate_game::<_, SubmitActionError, _>(store, game_id, |game| {
            logged
                .apply(&mut game.state)
                .unwrap_or_else(|error| panic!("the person's action is legal: {error}"));
            Ok((
                (BotGame::of(&game.state), game.state.action_count),
                Commit::SaveAction(Box::new(logged.clone())),
            ))
        })
        .await
        .unwrap_or_else(|_| panic!("the person's action is saved"))
    }

    /// The actions of the person's next decision, or `None` when the game
    /// does not wait on the person.
    pub(super) async fn next_actions(
        &mut self,
        store: &GameStore,
        game_id: &str,
    ) -> Option<Vec<GameAction>> {
        let game = stored(store, game_id).await;
        self.seat
            .decide(&game.state, None)
            .map(|decision| decision.actions)
    }

    /// Call once every action of a decision from `next_actions` is saved.
    pub(super) fn accepted(&mut self) {
        self.seat.accepted();
    }

    /// Takes one decision if the game waits on the person, and waits after
    /// each action until the bot's task ends. Returns false when the game
    /// does not wait on the person.
    pub(super) async fn decide(
        &mut self,
        store: &Arc<GameStore>,
        bots: &Arc<BotDrivers>,
        game_id: &str,
    ) -> bool {
        let Some(actions) = self.next_actions(store, game_id).await else {
            return false;
        };
        for action in actions {
            self.save(store, bots, game_id, action).await;
            bots.settled(game_id).await;
        }
        self.seat.accepted();
        true
    }

    /// Takes the person's decisions, telling no bot, until the game waits on
    /// the bot.
    pub(super) async fn decide_until_the_bot_waits(&mut self, store: &GameStore, game_id: &str) {
        for _ in 0..MAX_HUMAN_DECISIONS {
            let game = stored(store, game_id).await;
            let bot_id = bot_player(&game.state).expect("a bot seat").id.clone();
            if waits_on(&game.state, &bot_id) {
                return;
            }
            let actions = self
                .next_actions(store, game_id)
                .await
                .expect("the game waits on the person");
            for action in actions {
                self.save_unseen(store, game_id, action).await;
            }
            self.seat.accepted();
        }
        panic!("the game did not wait on the bot in {MAX_HUMAN_DECISIONS} decisions of the person");
    }

    /// Like `decide`, but returns while the bot's task still runs, as when
    /// the task waits for a decision slot.
    pub(super) async fn decide_ahead_of_the_bot(
        &mut self,
        store: &Arc<GameStore>,
        bots: &Arc<BotDrivers>,
        game_id: &str,
    ) -> bool {
        let Some(actions) = self.next_actions(store, game_id).await else {
            return false;
        };
        for action in actions {
            self.save(store, bots, game_id, action).await;
        }
        self.seat.accepted();
        true
    }
}

/// Has the person decide until `bots` parks a seat for the game, which
/// happens once the bot decided and the game waits on the person.
pub(super) async fn play_until_parked(
    store: &Arc<GameStore>,
    bots: &Arc<BotDrivers>,
    game_id: &str,
    person: &mut Person,
) {
    bots.settled(game_id).await;
    while bots.parked_trail(game_id).is_none() {
        assert!(
            person.decide(store, bots, game_id).await,
            "the game waits on nobody"
        );
    }
}
