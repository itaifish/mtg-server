use std::time::SystemTime;

use mtg_engine::action::LoggedAction;
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::card::PlayerId;
use mtg_engine::game::state::Timestamp;
use mtg_server_sdk::error::{
    CreateGameError, GetGameStateError, GetLegalActionsError, IllegalActionError, JoinGameError,
    LeaveGameError, ListGamesError, NotFoundError, ServerError, SetReadyError, SubmitActionError,
    UnauthorizedError, ValidationException,
};

use crate::conversions::Convert;
use crate::player_tokens::PlayerTokens;
use crate::store::{GameStore, StoredGame, Unconfirmed, WriteOutcome};

pub const INTERNAL_ERROR_MESSAGE: &str = "internal error";
pub const WRITE_UNCONFIRMED_MESSAGE: &str = "the server lost the reply to a write, and the \
     game or match changed before the server could check whether the write landed: read it \
     again and retry only if the change is missing";
/// Each attempt loses only to a write from another server, so a few
/// attempts are enough.
const MAX_WRITE_ATTEMPTS: usize = 5;
const UNAUTHORIZED_MESSAGE: &str = "player token is not valid for this player";

/// Carries the message for the client.
pub struct NotFound(pub String);
pub enum ServerErr {
    Internal,
    /// The store could not tell whether a write landed.
    WriteUnconfirmed,
}
pub struct Unauthorized;
/// Carries the message for the client.
pub struct InvalidInput(pub String);

impl NotFound {
    fn game(game_id: &str) -> Self {
        Self(format!("game {game_id} not found"))
    }
}

pub async fn get_game<E>(store: &GameStore, game_id: &str) -> Result<StoredGame, E>
where
    E: From<NotFound> + From<ServerErr>,
{
    let game = store
        .get(game_id)
        .await
        .map_err(server_err::<E>)?
        .ok_or_else(|| E::from(NotFound::game(game_id)))?;
    if game.state.lobby_expired(Timestamp::from(SystemTime::now())) {
        tracing::info!(game_id, "idle lobby expired");
        store
            .delete(game_id, game.version)
            .await
            .map_err(server_err::<E>)?;
        return Err(E::from(NotFound::game(game_id)));
    }
    Ok(game)
}

pub fn server_err<E: From<ServerErr>>(e: anyhow::Error) -> E {
    tracing::error!(%e, "store error");
    if e.downcast_ref::<Unconfirmed>().is_some() {
        E::from(ServerErr::WriteUnconfirmed)
    } else {
        E::from(ServerErr::Internal)
    }
}

/// What to do with a game once a change to it succeeds.
#[derive(Debug, Clone)]
pub enum Commit {
    Save,
    /// Saves the game and appends the action to its log in the same write.
    SaveAction(Box<LoggedAction>),
    Delete,
}

/// Reads the game, runs `change` on it and writes the result. A write from
/// another server between the read and the write makes this read the game
/// again and rerun `change`, so no change is ever lost. Requests on this
/// server wait for each other instead.
pub async fn mutate_game<T, E, F>(store: &GameStore, game_id: &str, mut change: F) -> Result<T, E>
where
    E: From<NotFound> + From<ServerErr>,
    F: FnMut(&mut StoredGame) -> Result<(T, Commit), E>,
{
    let _guard = store.lock(game_id).await;
    for _ in 0..MAX_WRITE_ATTEMPTS {
        let mut game = get_game::<E>(store, game_id).await?;
        let (value, commit) = change(&mut game)?;
        game.state.touch_lobby(Timestamp::from(SystemTime::now()));
        let outcome = match &commit {
            Commit::Save => store.save(&game).await,
            Commit::SaveAction(action) => store.save_action(&game, action).await,
            Commit::Delete => store.delete(game_id, game.version).await,
        }
        .map_err(server_err::<E>)?;
        if outcome == WriteOutcome::Written {
            return Ok(value);
        }
        tracing::info!(game_id, "game changed during the request, retrying");
    }
    tracing::error!(
        game_id,
        MAX_WRITE_ATTEMPTS,
        "game kept changing during the request"
    );
    Err(E::from(ServerErr::Internal))
}

/// Runs `change` on the game with `mutate_game` and saves the result.
pub async fn update_game<T, E, F>(store: &GameStore, game_id: &str, mut change: F) -> Result<T, E>
where
    E: From<NotFound> + From<ServerErr>,
    F: FnMut(&mut StoredGame) -> Result<T, E>,
{
    mutate_game(store, game_id, |game| Ok((change(game)?, Commit::Save))).await
}

/// The player who holds `token`. The caller cannot choose this value: it
/// comes from the tokens that the server issued.
pub fn authenticate<'a, E: From<Unauthorized>>(
    tokens: &'a PlayerTokens,
    token: &str,
) -> Result<&'a PlayerId, E> {
    tokens
        .player_for(token)
        .ok_or_else(|| E::from(Unauthorized))
}

/// Fails unless `token` belongs to `player_id`.
pub fn authorize_player<E: From<Unauthorized>>(
    tokens: &PlayerTokens,
    player_id: &str,
    token: &str,
) -> Result<(), E> {
    if authenticate::<E>(tokens, token)? == player_id {
        Ok(())
    } else {
        Err(E::from(Unauthorized))
    }
}

macro_rules! impl_from_helper {
    ($helper:ty, |$e:ident| $build:expr, $variant:ident, [$($err:ty),+ $(,)?]) => {
        $(
            impl From<$helper> for $err {
                fn from($e: $helper) -> Self {
                    Self::$variant($build)
                }
            }
        )+
    };
}

impl_from_helper!(
    NotFound,
    |e| NotFoundError { message: e.0 },
    NotFoundError,
    [
        JoinGameError,
        LeaveGameError,
        SetReadyError,
        GetGameStateError,
        SubmitActionError,
        GetLegalActionsError,
    ]
);

/// Implements `From<ServerErr>` for operation errors, whose variants the
/// service-wide `WriteUnconfirmedError` adds to every operation.
macro_rules! impl_from_server_err {
    ([$($err:ty),+ $(,)?]) => {
        $(
            impl From<$crate::handler_helpers::ServerErr> for $err {
                fn from(e: $crate::handler_helpers::ServerErr) -> Self {
                    match e {
                        $crate::handler_helpers::ServerErr::Internal => {
                            Self::ServerError(mtg_server_sdk::error::ServerError {
                                message: $crate::handler_helpers::INTERNAL_ERROR_MESSAGE.into(),
                            })
                        }
                        $crate::handler_helpers::ServerErr::WriteUnconfirmed => {
                            Self::WriteUnconfirmedError(mtg_server_sdk::error::WriteUnconfirmedError {
                                message: $crate::handler_helpers::WRITE_UNCONFIRMED_MESSAGE.into(),
                            })
                        }
                    }
                }
            }
        )+
    };
}
pub(crate) use impl_from_server_err;

impl_from_server_err!([
    CreateGameError,
    JoinGameError,
    LeaveGameError,
    ListGamesError,
    SetReadyError,
    GetGameStateError,
    SubmitActionError,
    GetLegalActionsError,
]);

impl_from_helper!(
    Unauthorized,
    |_e| UnauthorizedError {
        message: UNAUTHORIZED_MESSAGE.into()
    },
    UnauthorizedError,
    [
        LeaveGameError,
        SetReadyError,
        GetGameStateError,
        SubmitActionError,
        GetLegalActionsError,
    ]
);

impl_from_helper!(
    InvalidInput,
    |e| ValidationException {
        message: e.0,
        field_list: None
    },
    ValidationException,
    [CreateGameError, JoinGameError]
);

macro_rules! impl_from_action_error {
    ([$($err:ty),+ $(,)?]) => {
        $(
            impl Convert<ActionError> for $err {
                fn convert(e: ActionError) -> Self {
                    match e {
                        ActionError::PlayerNotFound(_) => Self::NotFoundError(NotFoundError {
                            message: e.to_string(),
                        }),
                        ActionError::Illegal(message) => {
                            Self::IllegalActionError(IllegalActionError { message })
                        }
                        ActionError::Unimplemented(_) => {
                            tracing::error!(error = %e, "action reached an unimplemented path");
                            Self::ServerError(ServerError {
                                message: INTERNAL_ERROR_MESSAGE.into(),
                            })
                        }
                    }
                }
            }
        )+
    };
}

impl_from_action_error!([SubmitActionError, SetReadyError]);

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_unconfirmed;
#[cfg(test)]
mod tests_unimplemented;
