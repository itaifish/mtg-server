use mtg_server_sdk::error::{
    CreateGameError, GetGameStateError, GetLegalActionsError, IllegalActionError, JoinGameError,
    LeaveGameError, ListGamesError, NotFoundError, ServerError, SetReadyError, SubmitActionError,
    UnauthorizedError, ValidationException,
};

use crate::engine::actions::ActionError;
use crate::game::card::PlayerId;
use crate::player_tokens::PlayerTokens;
use crate::store::{GameStore, StoredGame};

const INTERNAL_ERROR_MESSAGE: &str = "internal error";
const UNAUTHORIZED_MESSAGE: &str = "player token is not valid for this player";

/// Carries the message for the client.
pub struct NotFound(pub String);
pub struct ServerErr;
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
    store
        .get(game_id)
        .await
        .map_err(server_err::<E>)?
        .ok_or_else(|| E::from(NotFound::game(game_id)))
}

pub fn server_err<E: From<ServerErr>>(e: anyhow::Error) -> E {
    tracing::error!(%e, "store error");
    E::from(ServerErr)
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

impl_from_helper!(
    ServerErr,
    |_e| ServerError {
        message: INTERNAL_ERROR_MESSAGE.into()
    },
    ServerError,
    [
        CreateGameError,
        JoinGameError,
        LeaveGameError,
        ListGamesError,
        SetReadyError,
        GetGameStateError,
        SubmitActionError,
        GetLegalActionsError,
    ]
);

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
            impl From<ActionError> for $err {
                fn from(e: ActionError) -> Self {
                    match e {
                        ActionError::PlayerNotFound(_) => Self::NotFoundError(NotFoundError {
                            message: e.to_string(),
                        }),
                        ActionError::Illegal(message) => {
                            Self::IllegalActionError(IllegalActionError { message })
                        }
                        ActionError::Unimplemented(_) => Self::ServerError(ServerError {
                            message: e.to_string(),
                        }),
                    }
                }
            }
        )+
    };
}

impl_from_action_error!([SubmitActionError, SetReadyError]);

#[cfg(test)]
mod tests;
