use std::sync::Arc;

use mtg_engine::game::match_state::{MatchState, MatchStatus};
use mtg_engine::game::state::{GameState, GameStatus};
use mtg_server_sdk::error::{IllegalActionError, OfferRematchError};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::handler_helpers::{authorize_player, get_game, server_err, ServerErr, Unauthorized};
use crate::handlers::lobby::{seating_refusal, MAX_PLAYERS_PER_GAME};
use crate::store::{GameStore, StoredGame};

pub(super) const GAME_NOT_FINISHED: &str = "only a finished game has a rematch";
pub(super) const MATCH_CONTINUES: &str =
    "the match goes on with its next game, so it has no rematch yet";
pub(super) const LOBBY_NOT_OPEN: &str = "the offered game is not a lobby with a free seat";
/// Each attempt fails only when the recorded lobby stops being open between
/// two statements.
const MAX_OFFER_ATTEMPTS: usize = 3;

fn illegal(message: &str) -> OfferRematchError {
    OfferRematchError::IllegalActionError(IllegalActionError {
        message: message.into(),
    })
}

/// The game that the rematch of `finished` is recorded under: the last game
/// of its match, so both players reach one record from any game of the
/// match, or the game itself when it stands alone. `played_in` is the match
/// and its current game. The error says why the game has no rematch yet.
pub(super) fn rematch_key(
    finished: &GameState,
    played_in: Option<(&MatchState, &GameState)>,
) -> Result<String, &'static str> {
    if finished.status != GameStatus::Finished {
        return Err(GAME_NOT_FINISHED);
    }
    let Some((stored_match, current_game)) = played_in else {
        return Ok(finished.game_id.clone());
    };
    // The match row records a result when a request next reads the match,
    // so the row can still lack the result of its current game.
    let mut state = stored_match.clone();
    state.record_game(current_game);
    if state.status() != MatchStatus::Finished {
        return Err(MATCH_CONTINUES);
    }
    Ok(state.current_game().game_id.clone())
}

fn holds_a_seat(lobby: &StoredGame, token: &str) -> bool {
    lobby.state.players.iter().any(|player| {
        authorize_player::<OfferRematchError>(&lobby.tokens, &player.id, token).is_ok()
    })
}

/// Fails unless `lobby` has a free seat and `lobby_token` belongs to a
/// player who sits in it. Without the token check, a player of the finished
/// game could record the lobby of a stranger, and the opponent would join
/// it.
pub(super) fn check_offered_lobby(
    lobby: Option<&StoredGame>,
    lobby_token: Option<&str>,
) -> Result<(), OfferRematchError> {
    let lobby = lobby.ok_or_else(|| illegal(LOBBY_NOT_OPEN))?;
    if !lobby_token.is_some_and(|token| holds_a_seat(lobby, token)) {
        return Err(OfferRematchError::from(Unauthorized));
    }
    if seating_refusal(&lobby.state).is_some() {
        return Err(illegal(LOBBY_NOT_OPEN));
    }
    Ok(())
}

async fn record(store: &GameStore, key: &str, lobby_id: &str) -> Result<String, OfferRematchError> {
    for _ in 0..MAX_OFFER_ATTEMPTS {
        let recorded = store
            .offer_rematch(key, lobby_id, MAX_PLAYERS_PER_GAME)
            .await
            .map_err(server_err::<OfferRematchError>)?;
        if let Some(recorded) = recorded {
            return Ok(recorded);
        }
    }
    tracing::error!(key, MAX_OFFER_ATTEMPTS, "the rematch lobby kept changing");
    Err(OfferRematchError::from(ServerErr::Internal))
}

/// The current game of `stored_match`, which is `finished` unless the match
/// went on after it.
async fn current_game(
    store: &GameStore,
    stored_match: &MatchState,
    finished: &StoredGame,
) -> Result<GameState, OfferRematchError> {
    let current_game_id = &stored_match.current_game().game_id;
    if *current_game_id == finished.state.game_id {
        return Ok(finished.state.clone());
    }
    let current = get_game::<OfferRematchError>(store, current_game_id).await?;
    Ok(current.state)
}

pub async fn offer_rematch(
    input: input::OfferRematchInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::OfferRematchOutput, OfferRematchError> {
    let finished = get_game::<OfferRematchError>(&store, &input.game_id).await?;
    authorize_player::<OfferRematchError>(&finished.tokens, &input.player_id, &input.player_token)?;
    let stored_match = store
        .match_for_game(&input.game_id)
        .await
        .map_err(server_err::<OfferRematchError>)?;
    let played_in = match stored_match {
        Some(stored) => {
            let current = current_game(&store, &stored.state, &finished).await?;
            Some((stored.state, current))
        }
        None => None,
    };
    let key = rematch_key(
        &finished.state,
        played_in.as_ref().map(|(state, current)| (state, current)),
    )
    .map_err(illegal)?;

    let rematch_game_id = match input.rematch_game_id {
        Some(lobby_id) => {
            let lobby = store
                .get(&lobby_id)
                .await
                .map_err(server_err::<OfferRematchError>)?;
            check_offered_lobby(lobby.as_ref(), input.lobby_token.as_deref())?;
            let recorded = record(&store, &key, &lobby_id).await?;
            tracing::info!(game_id = %input.game_id, rematch_game_id = %recorded, "rematch offered");
            Some(recorded)
        }
        None => store
            .open_rematch(&key, MAX_PLAYERS_PER_GAME)
            .await
            .map_err(server_err::<OfferRematchError>)?,
    };
    Ok(output::OfferRematchOutput { rematch_game_id })
}
