use mtg_server_sdk::error::{ConcedeMatchError, SubmitActionError};

use super::{server_err, INTERNAL_ERROR_MESSAGE, WRITE_UNCONFIRMED_MESSAGE};
use crate::store::Unconfirmed;

#[test]
fn an_unconfirmed_write_maps_to_the_retryable_error() {
    let error: SubmitActionError = server_err(Unconfirmed.into());

    assert!(matches!(
        error,
        SubmitActionError::WriteUnconfirmedError(e) if e.message == WRITE_UNCONFIRMED_MESSAGE
    ));
}

#[test]
fn an_unconfirmed_write_maps_to_the_retryable_error_for_match_operations() {
    let error: ConcedeMatchError = server_err(Unconfirmed.into());

    assert!(matches!(error, ConcedeMatchError::WriteUnconfirmedError(_)));
}

#[test]
fn an_unconfirmed_write_under_context_still_maps_to_the_retryable_error() {
    let error: SubmitActionError =
        server_err(anyhow::Error::from(Unconfirmed).context("saving the game"));

    assert!(matches!(error, SubmitActionError::WriteUnconfirmedError(_)));
}

#[test]
fn any_other_store_error_stays_internal() {
    let error: SubmitActionError = server_err(anyhow::anyhow!("connection refused"));

    assert!(matches!(
        error,
        SubmitActionError::ServerError(e) if e.message == INTERNAL_ERROR_MESSAGE
    ));
}
