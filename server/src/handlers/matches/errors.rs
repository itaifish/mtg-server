use mtg_server_sdk::error::{
    ChoosePlayOrDrawError, ConcedeMatchError, GetMatchError, IllegalActionError, NotFoundError,
    ServerError, SubmitMatchDeckError, UnauthorizedError, ValidationException,
};

use crate::game::match_state::MatchError;
use crate::handler_helpers::{NotFound, ServerErr, Unauthorized, INTERNAL_ERROR_MESSAGE};

pub(super) const UNAUTHORIZED_MESSAGE: &str = "player token is not valid for this player";

/// Implements the conversions that the shared request helpers need for every
/// match operation error.
macro_rules! match_error_conversions {
    ($($error:ident),+ $(,)?) => {
        $(
            impl From<NotFound> for $error {
                fn from(e: NotFound) -> Self {
                    Self::NotFoundError(NotFoundError { message: e.0 })
                }
            }

            impl From<ServerErr> for $error {
                fn from(_e: ServerErr) -> Self {
                    Self::ServerError(ServerError {
                        message: INTERNAL_ERROR_MESSAGE.into(),
                    })
                }
            }
        )+
    };
}

/// The conversions for the operations a player takes with a token.
macro_rules! player_error_conversions {
    ($($error:ident),+ $(,)?) => {
        $(
            impl From<Unauthorized> for $error {
                fn from(_e: Unauthorized) -> Self {
                    Self::UnauthorizedError(UnauthorizedError {
                        message: UNAUTHORIZED_MESSAGE.into(),
                    })
                }
            }

            impl From<MatchError> for $error {
                fn from(e: MatchError) -> Self {
                    match e {
                        MatchError::Illegal(message) => {
                            Self::IllegalActionError(IllegalActionError {
                                message: message.into(),
                            })
                        }
                        MatchError::InvalidDeck(message) => {
                            Self::ValidationException(ValidationException {
                                message,
                                field_list: None,
                            })
                        }
                    }
                }
            }
        )+
    };
}

match_error_conversions!(
    GetMatchError,
    SubmitMatchDeckError,
    ChoosePlayOrDrawError,
    ConcedeMatchError,
);
player_error_conversions!(
    SubmitMatchDeckError,
    ChoosePlayOrDrawError,
    ConcedeMatchError
);
