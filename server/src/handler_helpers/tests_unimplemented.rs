use mtg_engine::engine::actions::ActionError;
use mtg_server_sdk::error::{SetReadyError, SubmitActionError};

use super::INTERNAL_ERROR_MESSAGE;
use crate::conversions::Convert;

const ENGINE_DETAIL: &str = "the cost Sacrifice(Equipment)";

#[test]
fn an_unimplemented_path_reaches_the_client_as_a_generic_internal_error() {
    let error = SubmitActionError::convert(ActionError::Unimplemented(ENGINE_DETAIL.into()));

    let SubmitActionError::ServerError(error) = error else {
        panic!("expected a server error");
    };
    assert_eq!(error.message, INTERNAL_ERROR_MESSAGE);
    assert!(!error.message.contains(ENGINE_DETAIL));
}

#[test]
fn every_action_error_target_hides_the_unimplemented_detail() {
    let error = SetReadyError::convert(ActionError::Unimplemented(ENGINE_DETAIL.into()));

    assert!(matches!(
        error,
        SetReadyError::ServerError(e) if e.message == INTERNAL_ERROR_MESSAGE
    ));
}
