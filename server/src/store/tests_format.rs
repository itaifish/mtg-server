use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, Player};

use super::tests_postgres::{remove, store};
use super::StoredGame;
use crate::player_tokens::PlayerTokens;

const TEST_RNG_SEED: u64 = 23;
const LIST_LIMIT: i64 = 100;
const NO_OFFSET: i64 = 0;

fn game(format: Format) -> StoredGame {
    let state = GameState::new(
        uuid::Uuid::new_v4().to_string(),
        "Format storage",
        vec![Player::new("alice", "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), format)
}

#[test]
fn every_format_round_trips_through_its_stored_name() {
    for format in [
        Format::Standard,
        Format::Modern,
        Format::Legacy,
        Format::Vintage,
        Format::Commander,
        Format::Pioneer,
        Format::Pauper,
        Format::Draft,
    ] {
        assert_eq!(Format::from_stored_name(format.stored_name()), Some(format));
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_stored_format_is_returned_by_reads_and_lists() {
    let writer = store().await;
    let reader = store().await;
    let game = game(Format::Modern);
    let game_id = game.state.game_id.clone();
    writer.create(game).await.unwrap();

    let loaded = reader.get(&game_id).await.unwrap().expect("game exists");
    assert_eq!(loaded.format, Format::Modern);

    let listed = reader
        .list(None, None, LIST_LIMIT, NO_OFFSET)
        .await
        .unwrap()
        .into_iter()
        .find(|item| item.game_id == game_id)
        .expect("game is listed");
    assert_eq!(listed.format, Format::Modern);

    remove(&game_id).await;
}
