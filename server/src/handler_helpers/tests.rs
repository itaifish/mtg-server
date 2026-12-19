use mtg_engine::engine::actions::ActionError;
use mtg_server_sdk::error::{
    CreateGameError, GetGameStateError, GetLegalActionsError, LeaveGameError, SetReadyError,
    SubmitActionError,
};

use super::{authenticate, authorize_player, InvalidInput, NotFound, ServerErr, Unauthorized};
use crate::conversions::Convert;
use crate::player_tokens::PlayerTokens;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const FORGED_TOKEN: &str = "not-a-token";

struct Seats {
    tokens: PlayerTokens,
    alice_token: String,
    bob_token: String,
}

fn two_seats() -> Seats {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let bob_token = tokens.issue(BOB);
    Seats {
        tokens,
        alice_token,
        bob_token,
    }
}

fn is_unauthorized<T>(result: Result<T, SubmitActionError>) -> bool {
    matches!(result, Err(SubmitActionError::UnauthorizedError(_)))
}

#[test]
fn authenticate_names_the_token_holder() {
    let seats = two_seats();

    let holder = authenticate::<GetGameStateError>(&seats.tokens, &seats.bob_token);

    assert_eq!(holder.unwrap(), BOB);
}

#[test]
fn authenticate_rejects_a_forged_or_empty_token() {
    let seats = two_seats();

    for token in [FORGED_TOKEN, "", ALICE] {
        let result = authenticate::<GetGameStateError>(&seats.tokens, token);
        assert!(
            matches!(result, Err(GetGameStateError::UnauthorizedError(_))),
            "{token:?}"
        );
    }
}

#[test]
fn player_with_the_matching_token_is_authorized() {
    let seats = two_seats();

    let result = authorize_player::<SubmitActionError>(&seats.tokens, ALICE, &seats.alice_token);

    assert!(result.is_ok());
}

#[test]
fn another_players_token_does_not_authorize() {
    let seats = two_seats();

    assert!(is_unauthorized(authorize_player(
        &seats.tokens,
        ALICE,
        &seats.bob_token
    )));
    assert!(is_unauthorized(authorize_player(
        &seats.tokens,
        BOB,
        &seats.alice_token
    )));
}

#[test]
fn forged_token_and_unknown_player_do_not_authorize() {
    let seats = two_seats();

    assert!(is_unauthorized(authorize_player(
        &seats.tokens,
        ALICE,
        FORGED_TOKEN
    )));
    assert!(is_unauthorized(authorize_player(&seats.tokens, ALICE, "")));
    assert!(is_unauthorized(authorize_player(
        &seats.tokens,
        UNKNOWN_PLAYER,
        &seats.alice_token
    )));
}

#[test]
fn revoked_token_does_not_authorize() {
    let mut seats = two_seats();
    seats.tokens.revoke(ALICE);

    assert!(is_unauthorized(authorize_player(
        &seats.tokens,
        ALICE,
        &seats.alice_token
    )));
}

#[test]
fn unauthorized_message_does_not_say_which_part_was_wrong() {
    let seats = two_seats();

    let wrong_token = authorize_player::<LeaveGameError>(&seats.tokens, ALICE, FORGED_TOKEN);
    let wrong_player =
        authorize_player::<LeaveGameError>(&seats.tokens, UNKNOWN_PLAYER, &seats.alice_token);

    let message = |result: Result<(), LeaveGameError>| match result {
        Err(LeaveGameError::UnauthorizedError(e)) => e.message,
        other => panic!("expected unauthorized, got {other:?}"),
    };
    assert_eq!(message(wrong_token), message(wrong_player));
}

#[test]
fn helper_errors_map_to_the_matching_api_errors() {
    assert!(matches!(
        GetLegalActionsError::from(NotFound("game g not found".into())),
        GetLegalActionsError::NotFoundError(e) if e.message == "game g not found"
    ));
    assert!(matches!(
        SetReadyError::from(ServerErr::Internal),
        SetReadyError::ServerError(_)
    ));
    assert!(matches!(
        SetReadyError::from(Unauthorized),
        SetReadyError::UnauthorizedError(_)
    ));
    assert!(matches!(
        CreateGameError::from(InvalidInput("unknown card: Foo".into())),
        CreateGameError::ValidationException(e) if e.message == "unknown card: Foo"
    ));
}

#[test]
fn action_errors_map_to_client_errors() {
    assert!(matches!(
        SubmitActionError::convert(ActionError::Illegal("not your turn".into())),
        SubmitActionError::IllegalActionError(e) if e.message == "not your turn"
    ));
    assert!(matches!(
        SetReadyError::convert(ActionError::PlayerNotFound(UNKNOWN_PLAYER.into())),
        SetReadyError::NotFoundError(e) if e.message == "player carol not found"
    ));
}
