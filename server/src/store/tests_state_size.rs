//! Measures the stored row and the GetGameState response of a mid-game of
//! every deck, and checks that card definitions are stored by name.

use hyper::body::to_bytes;
use mtg_engine::deck::format::Format;
use mtg_engine::game::card::{write_as, CardDefinition, CardInstance, WriteShape};
use mtg_engine::game::state::{GameState, GameStatus};
use mtg_engine::soak::{new_lobby, Bot, Style, MATCHUPS};
use mtg_server_sdk::server::protocol::rest_json_1::RestJson1;
use mtg_server_sdk::server::response::IntoResponse;
use serde_json::{json, Map, Value};

use crate::conversions::game_state_output_for_format;

const SEED: u64 = 1;
/// Each player has taken three turns.
const MID_GAME_TURN: u32 = 7;
const MAX_STEPS: u32 = 100_000;
const VIEWER: &str = "seat-1";
/// The mirror of each deck, in the order of `MATCHUPS`.
const MIRRORS: [(&str, usize); 4] = [("Boros", 0), ("Tron", 5), ("Affinity", 10), ("Rakdos", 15)];
/// The row with every definition embedded, divided by the row as stored.
const MIN_ROW_SHRINK: usize = 5;
/// The card text field of GetCard. The frontend reads card text from GetCard,
/// so GetGameState never carries it.
const CARD_TEXT_FIELD: &str = "oracleText";

/// The state just before the turn `MID_GAME_TURN` starts, or the last state
/// if the game ends sooner.
fn mid_game(matchup_index: usize) -> GameState {
    let lobby = new_lobby(MATCHUPS[matchup_index], SEED, Style::Classic);
    let mut state = lobby.state;
    let mut bot = Bot::new(SEED, Style::Classic);
    for _ in 0..MAX_STEPS {
        if state.status == GameStatus::Finished || state.turn_number >= MID_GAME_TURN {
            break;
        }
        match bot.step(&mut state) {
            Ok(Some(_)) => {}
            _ => break,
        }
    }
    state
}

/// A card in the shape that embeds its definition and writes every field.
fn embedded_card(card: &CardInstance) -> Value {
    let definition = |face: &CardDefinition| serde_json::to_value(face).expect("serializes");
    json!({
        "id": card.id,
        "owner": card.owner,
        "controller": card.controller,
        "definition": definition(&card.definition),
        "tapped": card.tapped,
        "summoning_sick": card.summoning_sick,
        "damage_marked": card.damage_marked,
        "counters": card.counters,
        "keywords": card.keywords.iter().collect::<Vec<_>>(),
        "loyalty_counters": card.loyalty_counters,
        "defense_counters": card.defense_counters,
        "damaged_by_deathtouch": card.damaged_by_deathtouch,
        "zone_timestamp": card.zone_timestamp,
        "protector": card.protector,
        "transformed": card.transformed,
        "other_face": card.other_face.as_deref().map(definition),
        "attached_to": card.attached_to,
        "is_copy": card.is_copy,
        "is_bestowed": card.is_bestowed,
        "is_emblem": card.is_emblem,
    })
}

/// The row in the shape that embeds every definition in full.
fn embedded_shape(state: &GameState) -> Value {
    let mut row = serde_json::to_value(state).expect("the state serializes");
    row["objects"] = state
        .objects
        .iter()
        .map(|(id, card)| (id.to_string(), embedded_card(card)))
        .collect::<Map<String, Value>>()
        .into();
    row
}

fn row_bytes(state: &GameState) -> usize {
    let _by_name = write_as(WriteShape::ByName);
    serde_json::to_vec(state)
        .expect("the state serializes")
        .len()
}

async fn response_body(state: &GameState) -> String {
    let output = game_state_output_for_format(state, Some(VIEWER), Format::Modern);
    let response = IntoResponse::<RestJson1>::into_response(output);
    let body = to_bytes(response.into_body())
        .await
        .expect("the body reads");
    String::from_utf8(body.to_vec()).expect("the body is UTF-8")
}

#[tokio::test]
async fn a_mid_game_row_stores_definitions_by_name() {
    let mut too_large = vec![];
    for (deck, matchup_index) in MIRRORS {
        let state = mid_game(matchup_index);
        let row = row_bytes(&state);
        let embedded = serde_json::to_vec(&embedded_shape(&state))
            .expect("serializes")
            .len();
        let body = response_body(&state).await;
        let response = body.len();
        println!(
            "{deck}: turn {}, {} objects, row {row} bytes, embedded row {embedded} bytes, response {response} bytes",
            state.turn_number,
            state.objects.len()
        );
        assert!(
            !body.contains(CARD_TEXT_FIELD),
            "the {deck} response carries card text"
        );
        if row * MIN_ROW_SHRINK > embedded {
            too_large.push(format!("{deck}: {row} of {embedded} bytes"));
        }
    }
    assert!(
        too_large.is_empty(),
        "rows over 1/{MIN_ROW_SHRINK} of the embedded shape: {too_large:?}"
    );
}
