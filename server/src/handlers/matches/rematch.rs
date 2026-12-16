use std::sync::Arc;

use mtg_server_sdk::error::{IllegalActionError, OfferRematchError};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::game::match_state::{MatchState, MatchStatus};
use crate::game::state::{GameState, GameStatus};
use crate::handler_helpers::{authorize_player, get_game, server_err, ServerErr};
use crate::store::GameStore;

pub(super) const GAME_NOT_FINISHED: &str = "only a finished game has a rematch";
pub(super) const MATCH_CONTINUES: &str =
    "the match goes on with its next game, so it has no rematch yet";
pub(super) const LOBBY_NOT_OPEN: &str = "the offered game is not a lobby that waits for players";
/// Each attempt fails only when the recorded lobby stops waiting for
/// players between two statements.
const MAX_OFFER_ATTEMPTS: usize = 3;

fn illegal(message: &str) -> OfferRematchError {
    OfferRematchError::IllegalActionError(IllegalActionError {
        message: message.into(),
    })
}

/// The game that the rematch of `finished` is recorded under: the last game
/// of its match, so both players reach one record from any game of the
/// match, or the game itself when it stands alone. The error says why the
/// game has no rematch yet.
pub(super) fn rematch_key(
    finished: &GameState,
    stored_match: Option<&MatchState>,
) -> Result<String, &'static str> {
    if finished.status != GameStatus::Finished {
        return Err(GAME_NOT_FINISHED);
    }
    let Some(stored_match) = stored_match else {
        return Ok(finished.game_id.clone());
    };
    // The match row records a result when a request next reads the match,
    // so the row can still lack the result of this game.
    let mut state = stored_match.clone();
    state.record_game(finished);
    if state.status() != MatchStatus::Finished {
        return Err(MATCH_CONTINUES);
    }
    Ok(state.current_game().game_id.clone())
}

async fn require_open_lobby(store: &GameStore, lobby_id: &str) -> Result<(), OfferRematchError> {
    let lobby = store
        .get(lobby_id)
        .await
        .map_err(server_err::<OfferRematchError>)?;
    match lobby {
        Some(lobby) if lobby.state.status == GameStatus::WaitingForPlayers => Ok(()),
        Some(_) | None => Err(illegal(LOBBY_NOT_OPEN)),
    }
}

async fn record(store: &GameStore, key: &str, lobby_id: &str) -> Result<String, OfferRematchError> {
    for _ in 0..MAX_OFFER_ATTEMPTS {
        let recorded = store
            .offer_rematch(key, lobby_id)
            .await
            .map_err(server_err::<OfferRematchError>)?;
        if let Some(recorded) = recorded {
            return Ok(recorded);
        }
    }
    tracing::error!(key, MAX_OFFER_ATTEMPTS, "the rematch lobby kept changing");
    Err(OfferRematchError::from(ServerErr::Internal))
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
    let key = rematch_key(
        &finished.state,
        stored_match.as_ref().map(|stored| &stored.state),
    )
    .map_err(illegal)?;

    let rematch_game_id = match input.rematch_game_id {
        Some(lobby_id) => {
            require_open_lobby(&store, &lobby_id).await?;
            let recorded = record(&store, &key, &lobby_id).await?;
            tracing::info!(game_id = %input.game_id, rematch_game_id = %recorded, "rematch offered");
            Some(recorded)
        }
        None => store
            .open_rematch(&key)
            .await
            .map_err(server_err::<OfferRematchError>)?,
    };
    Ok(output::OfferRematchOutput { rematch_game_id })
}
