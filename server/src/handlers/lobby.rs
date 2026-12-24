use std::sync::Arc;
use std::time::SystemTime;

use mtg_engine::deck::format::Format;
use mtg_engine::deck::loader::{load_deck, load_sideboard};
use mtg_engine::deck::validation::validate_deck;
use mtg_engine::engine::actions::pregame;
use mtg_engine::game::match_state::{MatchLength, MatchSeat};
use mtg_engine::game::state::{
    GameClock, GameState, GameStatus, Player, Timestamp, LOBBY_IDLE_LIMIT,
};
use mtg_server_sdk::error::{
    CreateGameError, GameFullError, IllegalActionError, JoinGameError, LeaveGameError,
    ListGamesError, SetReadyError,
};
use mtg_server_sdk::model::DecklistEntry;
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};
use uuid::Uuid;

use crate::bot::{BotDrivers, BotGame};
use crate::conversions::{deck_entries, entry_parts, sideboard_entries, Convert, ConvertInto};
use crate::game_seed::GameSeed;
use crate::handler_helpers::{
    authorize_player, mutate_game, server_err, update_game, Commit, InvalidInput,
};
use crate::player_tokens::PlayerTokens;
use crate::store::{GameStore, StoredGame};

use super::bot_opponent::{check_room, seat_bot};
use super::matches::view::requested_deck;
use super::matches::{new_match, retried, sync_lobby_seats};

const DEFAULT_LIST_LIMIT: i32 = 20;
const MAX_LIST_LIMIT: i32 = 100;
/// The lobby seats two players. The engine can run more, but no format the
/// lobby offers is multiplayer.
pub(super) const MAX_PLAYERS_PER_GAME: usize = 2;
/// The player has already left the game when the match seats are synced,
/// and a failed sync leaves that player's seat and token on the match. The
/// sync builds the seats from the game row, so running it again is safe.
const LEAVE_SYNC_ATTEMPTS: usize = 2;
const GAME_NOT_ACCEPTING_MESSAGE: &str = "game is not accepting players";
const GAME_FULL_MESSAGE: &str = "game is full";

/// Checks a client's decklist against the rules of `format`, then puts its
/// cards into the player's library.
pub(super) fn load_decklist(
    state: &mut GameState,
    player_id: &str,
    format: Format,
    decklist: &[DecklistEntry],
    sideboard: Option<&[DecklistEntry]>,
) -> Result<(), InvalidInput> {
    let entries = deck_entries(decklist.iter().map(entry_parts)).map_err(InvalidInput)?;
    let sideboard = sideboard_entries(sideboard.unwrap_or_default().iter().map(entry_parts))
        .map_err(InvalidInput)?;
    validate_deck(format, &entries, &sideboard).map_err(|error| InvalidInput(error.to_string()))?;
    load_deck(state, player_id, &entries).map_err(InvalidInput)?;
    load_sideboard(state, player_id, &sideboard).map_err(InvalidInput)
}

/// Why `state` cannot seat another player, if it cannot.
pub(super) fn seating_refusal(state: &GameState) -> Option<&'static str> {
    if state.status != GameStatus::WaitingForPlayers {
        Some(GAME_NOT_ACCEPTING_MESSAGE)
    } else if state.players.len() >= MAX_PLAYERS_PER_GAME {
        Some(GAME_FULL_MESSAGE)
    } else {
        None
    }
}

/// Seats a joining player after checking their deck against the format the
/// game was created with.
pub(super) fn seat_joining_player(
    game: &mut StoredGame,
    player_name: &str,
    decklist: &[DecklistEntry],
    sideboard: Option<&[DecklistEntry]>,
) -> Result<(String, String), JoinGameError> {
    if let Some(message) = seating_refusal(&game.state) {
        return Err(JoinGameError::GameFullError(GameFullError {
            message: message.into(),
        }));
    }

    let player_id = Uuid::new_v4().to_string();
    game.state
        .add_player(Player::new(player_id.clone(), player_name.to_string()));
    load_decklist(
        &mut game.state,
        &player_id,
        game.format,
        decklist,
        sideboard,
    )?;
    let player_token = game.tokens.issue(&player_id);
    Ok((player_id, player_token))
}

/// Takes back the seat of a player whose join failed after the game was
/// saved, so that the lobby does not hold a player without a token. Then
/// syncs the match again in case the failed sync saved the seat.
async fn unseat(store: &GameStore, game_id: &str, player_id: &str) {
    let undone = mutate_game::<_, JoinGameError, _>(store, game_id, |game| {
        if game.state.status != GameStatus::WaitingForPlayers
            || game.state.get_player(player_id).is_none()
        {
            return Ok((false, Commit::Save));
        }
        game.state.remove_player(player_id);
        game.tokens.revoke(player_id);
        let commit = if game.state.players.is_empty() {
            Commit::Delete
        } else {
            Commit::Save
        };
        Ok((true, commit))
    })
    .await;
    match undone {
        Ok(true) => {
            if let Err(error) = sync_lobby_seats(store, game_id, None).await {
                tracing::error!(game_id, player_id, %error, "match seats not synced after unseating");
            }
        }
        Ok(false) => tracing::warn!(game_id, player_id, "the failed join could not be undone"),
        Err(_) => tracing::error!(game_id, player_id, "undoing the failed join failed"),
    }
}

/// The page of games to read, as `(limit, offset)`. Values outside the
/// allowed range move to the nearest allowed value.
pub(super) fn list_page(limit: Option<i32>, offset: Option<i32>) -> (i64, i64) {
    let limit = limit.unwrap_or(DEFAULT_LIST_LIMIT).clamp(1, MAX_LIST_LIMIT);
    let offset = offset.unwrap_or(0).max(0);
    (i64::from(limit), i64::from(offset))
}

pub async fn create_game(
    input: input::CreateGameInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(game_seed): Extension<GameSeed>,
    Extension(bots): Extension<Arc<BotDrivers>>,
) -> Result<output::CreateGameOutput, CreateGameError> {
    let game_id = Uuid::new_v4().to_string();
    let player_id = Uuid::new_v4().to_string();
    let player_name = input.player_name.into_inner();

    let mut state = GameState::new(
        game_id.clone(),
        input.game_name.into_inner(),
        vec![Player::new(player_id.clone(), player_name.clone())],
        game_seed.next_seed(),
    );
    let format = Format::convert(input.format.clone());
    let sideboard = input
        .sideboard
        .as_ref()
        .map(|sideboard| sideboard.inner().as_slice());
    load_decklist(
        &mut state,
        &player_id,
        format,
        input.decklist.inner(),
        sideboard,
    )?;
    let bot_seat = match &input.bot_opponent {
        Some(opponent) => {
            check_room(&bots)?;
            let human_deck = (
                input.decklist.inner().as_slice(),
                sideboard.unwrap_or_default(),
            );
            Some(seat_bot(
                bots.opponent(),
                &mut state,
                format,
                &player_id,
                human_deck,
                opponent,
            )?)
        }
        None => None,
    };

    state.timing.clock = input
        .time_bank
        .as_ref()
        .map(|bank| GameClock::new(bank.convert_into()));
    state.touch_lobby(Timestamp::from(SystemTime::now()));

    let mut tokens = PlayerTokens::default();
    let player_token = tokens.issue(&player_id);

    let game = StoredGame::new(state, tokens, format);
    let bot_game = BotGame::of(&game.state);
    let match_id = match input.match_length.as_ref().map(MatchLength::convert) {
        Some(length) => {
            let deck = requested_deck(input.decklist.inner(), sideboard.unwrap_or_default())
                .map_err(InvalidInput)?;
            let mut stored_match =
                new_match(&game, length, MatchSeat::new(&player_id, player_name, deck));
            if let Some(seat) = bot_seat {
                stored_match.state.add_seat(seat);
            }
            store
                .create_match(&game, &stored_match)
                .await
                .map_err(server_err::<CreateGameError>)?;
            Some(stored_match.state.match_id)
        }
        None => {
            store
                .create(game)
                .await
                .map_err(server_err::<CreateGameError>)?;
            None
        }
    };

    let against_bot = input.bot_opponent.is_some();
    if let Some(game) = bot_game {
        bots.kick(&store, game);
    }

    tracing::info!(%game_id, %player_id, ?format, ?match_id, against_bot, "game created");
    Ok(output::CreateGameOutput {
        game_id,
        player_id,
        player_token,
        match_id,
    })
}

pub async fn join_game(
    input: input::JoinGameInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::JoinGameOutput, JoinGameError> {
    let sideboard = input
        .sideboard
        .as_ref()
        .map(|sideboard| sideboard.inner().as_slice());
    let deck = requested_deck(input.decklist.inner(), sideboard.unwrap_or_default())
        .map_err(InvalidInput)?;
    let (player_id, player_token) =
        update_game::<_, JoinGameError, _>(&store, &input.game_id, |game| {
            seat_joining_player(
                game,
                input.player_name.as_str(),
                input.decklist.inner(),
                sideboard,
            )
        })
        .await?;

    let joined = MatchSeat::new(&player_id, input.player_name.as_str(), deck);
    let match_id = match sync_lobby_seats(&store, &input.game_id, Some(&joined)).await {
        Ok(match_id) => match_id,
        Err(error) => {
            unseat(&store, &input.game_id, &player_id).await;
            return Err(server_err::<JoinGameError>(error));
        }
    };

    tracing::info!(game_id = %input.game_id, %player_id, ?match_id, "player joined");
    Ok(output::JoinGameOutput {
        player_id,
        player_token,
        match_id,
    })
}

pub async fn leave_game(
    input: input::LeaveGameInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::LeaveGameOutput, LeaveGameError> {
    let players_remaining = mutate_game::<_, LeaveGameError, _>(&store, &input.game_id, |game| {
        authorize_player::<LeaveGameError>(&game.tokens, &input.player_id, &input.player_token)?;

        if game.state.status != GameStatus::WaitingForPlayers {
            return Err(LeaveGameError::IllegalActionError(IllegalActionError {
                message: "can only leave during lobby phase".into(),
            }));
        }

        game.state.remove_player(&input.player_id);
        game.tokens.revoke(&input.player_id);
        let commit = if game.state.players.is_empty() {
            Commit::Delete
        } else {
            Commit::Save
        };
        Ok((game.state.players.len() as i32, commit))
    })
    .await?;
    if players_remaining > 0 {
        retried(LEAVE_SYNC_ATTEMPTS, || {
            sync_lobby_seats(&store, &input.game_id, None)
        })
        .await
        .map_err(server_err::<LeaveGameError>)?;
    }

    tracing::info!(game_id = %input.game_id, player_id = %input.player_id, "player left");
    Ok(output::LeaveGameOutput {
        game_id: input.game_id,
        players_remaining,
    })
}

pub async fn list_games(
    input: input::ListGamesInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::ListGamesOutput, ListGamesError> {
    let (limit, offset) = list_page(input.limit, input.offset);

    let expired = store
        .purge_idle_lobbies(LOBBY_IDLE_LIMIT)
        .await
        .map_err(server_err::<ListGamesError>)?;
    if expired > 0 {
        tracing::info!(expired, "idle lobbies expired");
    }

    let games = store
        .list(
            input.status.map(ConvertInto::convert_into),
            input.search.as_ref().map(|search| search.as_str()),
            limit,
            offset,
        )
        .await
        .map_err(server_err::<ListGamesError>)?;

    Ok(output::ListGamesOutput {
        games: games.into_iter().map(Into::into).collect(),
    })
}

pub async fn set_ready(
    input: input::SetReadyInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::SetReadyOutput, SetReadyError> {
    let (all_ready, status) = update_game::<_, SetReadyError, _>(&store, &input.game_id, |game| {
        authorize_player::<SetReadyError>(&game.tokens, &input.player_id, &input.player_token)?;
        let all_ready = pregame::set_ready(&mut game.state, &input.player_id, input.ready)
            .map_err(SetReadyError::convert)?;
        Ok((all_ready, game.state.status))
    })
    .await?;

    Ok(output::SetReadyOutput {
        game_id: input.game_id,
        all_ready,
        status: status.convert_into(),
    })
}
