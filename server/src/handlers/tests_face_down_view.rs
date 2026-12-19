use mtg_engine::cards::card_by_name;
use mtg_engine::deck::format::Format;
use mtg_engine::game::effect::allosaurus::{face_down_definition, FACE_DOWN_NAME};
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_object, two_player_game};
use mtg_engine::game::state::{GameState, Timestamp};
use mtg_server_sdk::error::GetGameStateError;
use mtg_server_sdk::model as api;

use super::gameplay::game_state_view;
use crate::handler_helpers::authenticate;
use crate::player_tokens::PlayerTokens;
use crate::store::StoredGame;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const MANIFESTED: &str = "Mystical Dispute";
const NOW_MILLIS: u64 = 1_000;

struct Seats {
    game: StoredGame,
    alice_token: String,
    bob_token: String,
    face_down: i64,
}

/// CR 701.40a: Alice controls a manifested Mystical Dispute.
fn seats() -> Seats {
    let mut state: GameState = two_player_game();
    state.phase = Phase::PrecombatMain;
    let object_id = add_object(&mut state, ALICE, card_by_name(MANIFESTED).unwrap().clone());
    let card = state.objects.get_mut(&object_id).unwrap();
    let face_down = face_down_definition(&card.definition);
    card.become_copy(face_down);
    state.battlefield.insert(object_id);
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let bob_token = tokens.issue(BOB);
    Seats {
        game: StoredGame::new(state, tokens, Format::Modern),
        alice_token,
        bob_token,
        face_down: object_id as i64,
    }
}

/// The face-down permanent as the caller with `token` reads it.
fn seen_with(seats: &Seats, token: Option<&str>) -> api::PermanentInfo {
    let viewer = token
        .map(|token| authenticate::<GetGameStateError>(&seats.game.tokens, token).unwrap())
        .map(String::as_str);
    let view = game_state_view(
        &seats.game,
        viewer,
        None,
        Timestamp::from_millis(NOW_MILLIS),
    );
    view.battlefield
        .unwrap()
        .into_iter()
        .find(|permanent| permanent.object_id == seats.face_down)
        .expect("the face-down permanent")
}

#[test]
fn the_controllers_token_shows_the_card_the_face_down_permanent_is() {
    let seats = seats();

    let seen = seen_with(&seats, Some(&seats.alice_token));

    assert_eq!(seen.name, FACE_DOWN_NAME);
    let card = seen.face_down_card.expect("the controller sees the card");
    assert_eq!(card.name, MANIFESTED);
}

#[test]
fn the_opponents_token_and_no_token_show_no_card() {
    let seats = seats();

    for token in [Some(seats.bob_token.as_str()), None] {
        let seen = seen_with(&seats, token);
        assert_eq!(seen.name, FACE_DOWN_NAME);
        assert_eq!(seen.oracle_id, "");
        assert_eq!(seen.face_down_card, None);
    }
}
