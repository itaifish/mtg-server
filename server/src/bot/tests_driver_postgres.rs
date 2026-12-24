//! A person plays the bot through the handlers and a real Postgres. Run with
//! `MTG_TEST_DATABASE_URL="host=localhost port=5432 user=mtg_admin password=localdev dbname=mtg" cargo test -- --ignored`.

use std::sync::Arc;

use mtg_engine::game::match_state::MatchStatus;
use mtg_engine::game::state::GameStatus;
use mtg_engine::replay::replay;
use mtg_engine::soak::Deck;
use mtg_server_sdk::error::{CreateGameError, JoinGameError};
use mtg_server_sdk::input::{
    ChoosePlayOrDrawInput, GetGameStateInput, GetMatchInput, JoinGameInput, SubmitMatchDeckInput,
};
use mtg_server_sdk::model::{Decklist, PlayOrDraw, PlayerName, Sideboard};
use mtg_server_sdk::server::request::extension::Extension;

use super::availability::BotOpponent;
use super::driver::BotDrivers;
use super::seat::bot_player;
use super::tests_support::client_deck;
use super::tests_support_postgres::{
    create, drivers, kick_after_a_read, seeds, store, stored, Person, MAX_HUMAN_DECISIONS,
};
use crate::handlers::{
    choose_play_or_draw, get_game_state, get_match, join_game, submit_match_deck,
};
use crate::store::{GameStore, StoredGame};

const BEST_OF_THREE: &str = "BEST_OF_THREE";
const JOINER_NAME: &str = "Stranger";
/// The server is restarted after this many decisions of the person.
const DECISIONS_BEFORE_RESTART: usize = 30;

/// Plays the game to its end. With `restart_after`, the bot's part of the
/// server is replaced once the person has taken that many decisions.
async fn play_to_the_end(
    store: &Arc<GameStore>,
    mut bots: Arc<BotDrivers>,
    game_id: &str,
    person: &mut Person,
    restart_after: Option<usize>,
) -> StoredGame {
    for decisions in 0..MAX_HUMAN_DECISIONS {
        bots.settled(game_id).await;
        let game = stored(store, game_id).await;
        if game.state.status == GameStatus::Finished {
            return game;
        }
        if restart_after == Some(decisions) {
            bots = drivers();
        }
        if !person.decide(store, &bots, game_id).await {
            // The game waits on the bot and no task plays it, as after a
            // restart. Any read of the game starts the bot again.
            kick_after_a_read(store, &bots, &game.state);
        }
    }
    panic!("the game did not end in {MAX_HUMAN_DECISIONS} decisions of the person");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_game_against_the_bot_plays_to_its_end_through_the_store() {
    let store = store().await;
    let bots = drivers();
    let created = create(&store, &bots, None)
        .await
        .unwrap_or_else(|_| panic!("the game is created"));
    let game_id = created.game_id.as_str();

    let seated = stored(&store, game_id).await;
    let bot_id = bot_player(&seated.state).expect("a bot seat").id.clone();
    assert_eq!(seated.state.players.len(), 2);
    assert_ne!(seated.state.status, GameStatus::WaitingForPlayers);
    let tokens = serde_json::to_value(&seated.tokens).expect("the tokens serialize");
    let holders: Vec<&String> = tokens.as_object().expect("a token map").keys().collect();
    assert_eq!(holders, [&created.player_id]);

    let (main, sideboard) = client_deck(Deck::EsperGoryos);
    let joined = join_game(
        JoinGameInput {
            game_id: game_id.to_string(),
            player_name: PlayerName::try_from(JOINER_NAME.to_string()).expect("a player name"),
            decklist: Decklist::try_from(main).expect("a decklist"),
            sideboard: Some(Sideboard::try_from(sideboard).expect("a sideboard")),
        },
        Extension(Arc::clone(&store)),
    )
    .await;
    assert!(matches!(joined, Err(JoinGameError::GameFullError(_))));

    let mut person = Person::new(&created.player_id);
    let finished = play_to_the_end(
        &store,
        bots,
        game_id,
        &mut person,
        Some(DECISIONS_BEFORE_RESTART),
    )
    .await;

    let log = store
        .game_log(game_id)
        .await
        .expect("read the log")
        .expect("a started game has a log");
    let replayed = replay(&log).expect("the log replays");
    assert_eq!(replayed.action_count, finished.state.action_count);
    assert_eq!(replayed.status, GameStatus::Finished);
    for player in [created.player_id.as_str(), bot_id.as_str()] {
        assert!(
            log.actions.iter().any(|action| action.player_id == player),
            "the log has no action of {player}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn no_game_against_the_bot_is_created_while_no_bot_is_offered() {
    let store = store().await;
    let bots = BotDrivers::new(BotOpponent::configured(None, None), seeds());

    let refused = create(&store, &bots, None).await;

    let Err(CreateGameError::ValidationException(error)) = refused else {
        panic!("the game was created or failed another way");
    };
    let why = bots.opponent().unavailable().expect("no bot is offered");
    assert_eq!(error.message, why.reason());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_bot_plays_the_next_game_of_a_match() {
    let store = store().await;
    let bots = drivers();
    let created = create(&store, &bots, Some(BEST_OF_THREE))
        .await
        .unwrap_or_else(|_| panic!("the match is created"));
    let match_id = created.match_id.clone().expect("the game starts a match");
    let first_game = created.game_id.as_str();
    let mut person = Person::new(&created.player_id);
    play_to_the_end(&store, Arc::clone(&bots), first_game, &mut person, None).await;

    let between = get_match(
        GetMatchInput {
            game_id: first_game.to_string(),
            player_token: Some(created.player_token.clone()),
        },
        Extension(Arc::clone(&store)),
        Extension(seeds()),
    )
    .await
    .unwrap_or_else(|_| panic!("the match is read"));
    assert_eq!(between.r#match.match_id, match_id);
    let (main, sideboard) = client_deck(Deck::BorosEnergy);
    submit_match_deck(
        SubmitMatchDeckInput {
            match_id: match_id.clone(),
            player_id: created.player_id.clone(),
            player_token: created.player_token.clone(),
            decklist: Decklist::try_from(main).expect("a decklist"),
            sideboard: Sideboard::try_from(sideboard).expect("a sideboard"),
        },
        Extension(Arc::clone(&store)),
        Extension(seeds()),
    )
    .await
    .unwrap_or_else(|_| panic!("the person submits a deck"));
    let waiting = store
        .get_match(&match_id)
        .await
        .expect("read the match")
        .expect("the match exists");
    if waiting.state.status() == MatchStatus::Sideboarding {
        // The person lost the first game, so the choice is theirs.
        choose_play_or_draw(
            ChoosePlayOrDrawInput {
                match_id: match_id.clone(),
                player_id: created.player_id.clone(),
                player_token: created.player_token.clone(),
                choice: PlayOrDraw::try_from("PLAY").expect("a choice"),
            },
            Extension(Arc::clone(&store)),
            Extension(seeds()),
        )
        .await
        .unwrap_or_else(|_| panic!("the person chooses"));
    }

    let stored_match = store
        .get_match(&match_id)
        .await
        .expect("read the match")
        .expect("the match exists");
    let second_game = stored_match.state.current_game().game_id.clone();
    assert_ne!(second_game, first_game);
    get_game_state(
        GetGameStateInput {
            game_id: second_game.clone(),
            player_token: Some(created.player_token.clone()),
            known_action_count: None,
        },
        Extension(Arc::clone(&store)),
        Extension(Arc::clone(&bots)),
    )
    .await
    .unwrap_or_else(|_| panic!("the next game is read"));
    bots.settled(&second_game).await;

    let next = stored(&store, &second_game).await;
    let bot = bot_player(&next.state).expect("the next game has the bot seat");
    assert!(bot.pregame.has_kept, "the bot has not kept a hand");
}
