use std::sync::Arc;

use mtg_server_sdk::error::{
    CreateGameError, GameFullError, IllegalActionError, JoinGameError, LeaveGameError,
    ListGamesError, SetReadyError,
};
use mtg_server_sdk::model::DecklistEntry;
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};
use uuid::Uuid;

use crate::conversions::{deck_entries, sideboard_entries};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::engine::actions::pregame;
use crate::game::state::{GameState, GameStatus, Player};
use crate::game_seed::GameSeed;
use crate::handler_helpers::{authorize_player, get_game, server_err, InvalidInput};
use crate::player_tokens::PlayerTokens;
use crate::store::{GameStore, StoredGame};

const DEFAULT_LIST_LIMIT: i32 = 20;
const MAX_LIST_LIMIT: i32 = 100;

/// Puts the cards of a client's decklist into the player's library.
pub(super) fn load_decklist(
    state: &mut GameState,
    player_id: &str,
    decklist: &[DecklistEntry],
    sideboard: Option<&[DecklistEntry]>,
) -> Result<(), InvalidInput> {
    let entries = deck_entries(decklist).map_err(InvalidInput)?;
    load_deck(state, player_id, &entries).map_err(InvalidInput)?;
    let sideboard = sideboard_entries(sideboard.unwrap_or_default()).map_err(InvalidInput)?;
    load_sideboard(state, player_id, &sideboard).map_err(InvalidInput)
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
) -> Result<output::CreateGameOutput, CreateGameError> {
    let game_id = Uuid::new_v4().to_string();
    let player_id = Uuid::new_v4().to_string();

    let mut state = GameState::new(
        game_id.clone(),
        input.game_name,
        vec![Player::new(player_id.clone(), input.player_name)],
        game_seed.next_seed(),
    );
    load_decklist(
        &mut state,
        &player_id,
        &input.decklist,
        input.sideboard.as_deref(),
    )?;

    let mut tokens = PlayerTokens::default();
    let player_token = tokens.issue(&player_id);

    store
        .create(StoredGame { state, tokens })
        .await
        .map_err(server_err::<CreateGameError>)?;

    tracing::info!(%game_id, %player_id, format = ?input.format, "game created");
    Ok(output::CreateGameOutput {
        game_id,
        player_id,
        player_token,
    })
}

pub async fn join_game(
    input: input::JoinGameInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::JoinGameOutput, JoinGameError> {
    let StoredGame {
        mut state,
        mut tokens,
    } = get_game::<JoinGameError>(&store, &input.game_id).await?;

    if state.status != GameStatus::WaitingForPlayers {
        return Err(JoinGameError::GameFullError(GameFullError {
            message: "game is not accepting players".into(),
        }));
    }

    let player_id = Uuid::new_v4().to_string();
    state.add_player(Player::new(player_id.clone(), input.player_name));
    load_decklist(
        &mut state,
        &player_id,
        &input.decklist,
        input.sideboard.as_deref(),
    )?;
    let player_token = tokens.issue(&player_id);

    store
        .update_with_tokens(StoredGame { state, tokens })
        .await
        .map_err(server_err::<JoinGameError>)?;

    tracing::info!(game_id = %input.game_id, %player_id, "player joined");
    Ok(output::JoinGameOutput {
        player_id,
        player_token,
    })
}

pub async fn leave_game(
    input: input::LeaveGameInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::LeaveGameOutput, LeaveGameError> {
    let StoredGame {
        mut state,
        mut tokens,
    } = get_game::<LeaveGameError>(&store, &input.game_id).await?;
    authorize_player::<LeaveGameError>(&tokens, &input.player_id, &input.player_token)?;

    if state.status != GameStatus::WaitingForPlayers {
        return Err(LeaveGameError::IllegalActionError(IllegalActionError {
            message: "can only leave during lobby phase".into(),
        }));
    }

    state.remove_player(&input.player_id);
    tokens.revoke(&input.player_id);
    let players_remaining = state.players.len() as i32;

    let saved = if state.players.is_empty() {
        store.delete(&input.game_id).await
    } else {
        store.update_with_tokens(StoredGame { state, tokens }).await
    };
    saved.map_err(server_err::<LeaveGameError>)?;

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

    let games = store
        .list(
            input.status.map(Into::into),
            input.search.as_deref(),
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
    let StoredGame { mut state, tokens } =
        get_game::<SetReadyError>(&store, &input.game_id).await?;
    authorize_player::<SetReadyError>(&tokens, &input.player_id, &input.player_token)?;

    let all_ready = pregame::set_ready(&mut state, &input.player_id, input.ready)?;
    let status = state.status;

    store
        .update(state)
        .await
        .map_err(server_err::<SetReadyError>)?;

    Ok(output::SetReadyOutput {
        game_id: input.game_id,
        all_ready,
        status: status.into(),
    })
}
