use mtg_engine::game::match_state::MatchError;
use mtg_server_sdk::error::{
    ChoosePlayOrDrawError, ConcedeMatchError, GetMatchError, IllegalActionError, NotFoundError,
    OfferRematchError, SubmitMatchDeckError, UnauthorizedError, ValidationException,
};

use crate::conversions::Convert;
use crate::handler_helpers::{impl_from_server_err, NotFound, Unauthorized};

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

            impl Convert<MatchError> for $error {
                fn convert(e: MatchError) -> Self {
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
    OfferRematchError,
);
impl_from_server_err!([
    GetMatchError,
    SubmitMatchDeckError,
    ChoosePlayOrDrawError,
    ConcedeMatchError,
    OfferRematchError,
]);
player_error_conversions!(
    SubmitMatchDeckError,
    ChoosePlayOrDrawError,
    ConcedeMatchError,
    OfferRematchError,
);
