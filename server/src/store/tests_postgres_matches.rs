use mtg_engine::deck::format::Format;
use mtg_engine::game::match_state::{MatchDeck, MatchLength, MatchSeat, MatchState};
use mtg_engine::game::state::{GameState, Player};
use uuid::Uuid;

use super::matches::StoredMatch;
use super::tests_postgres::{connect, store};
use super::{StoredGame, WriteOutcome};
use crate::player_tokens::PlayerTokens;

const TEST_RNG_SEED: u64 = 13;
const ALICE: &str = "alice";

fn first_game() -> StoredGame {
    let state = GameState::new(
        Uuid::new_v4().to_string(),
        "Match game",
        vec![Player::new(ALICE, "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame::new(state, PlayerTokens::default(), Format::Modern)
}

fn new_match(game: &StoredGame) -> StoredMatch {
    let state = MatchState::new(
        Uuid::new_v4().to_string(),
        "Match",
        MatchLength::BestOfThree,
        MatchSeat::new(ALICE, "Alice", MatchDeck::default()),
        game.state.game_id.clone(),
        None,
    );
    StoredMatch::new(state, game.tokens.clone(), game.format)
}

async fn remove(stored: &StoredMatch) {
    let client = connect().await;
    for game in &stored.state.games {
        client
            .execute("DELETE FROM games WHERE game_id = $1", &[&game.game_id])
            .await
            .expect("delete the test game");
    }
    client
        .execute(
            "DELETE FROM matches WHERE match_id = $1",
            &[&stored.state.match_id],
        )
        .await
        .expect("delete the test match");
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_match_is_created_with_its_first_game_and_found_by_it() {
    let store = store().await;
    let game = first_game();
    let stored = new_match(&game);

    store.create_match(&game, &stored).await.unwrap();

    let found = store
        .match_for_game(&game.state.game_id)
        .await
        .unwrap()
        .expect("the match of the game");
    assert_eq!(found.state, stored.state);
    assert_eq!(found.format, Format::Modern);
    assert!(store.get(&game.state.game_id).await.unwrap().is_some());
    remove(&stored).await;
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn the_next_game_is_written_with_the_match_or_not_at_all() {
    let store = store().await;
    let game = first_game();
    let stored = new_match(&game);
    store.create_match(&game, &stored).await.unwrap();

    let mut advanced = store
        .get_match(&stored.state.match_id)
        .await
        .unwrap()
        .unwrap();
    let next = first_game();
    advanced.state.begin_game(next.state.game_id.clone());
    let written = store.save_match_with_game(&advanced, &next).await.unwrap();

    let stale_next = first_game();
    let mut stale = stored.clone();
    stale.state.begin_game(stale_next.state.game_id.clone());
    let conflict = store
        .save_match_with_game(&stale, &stale_next)
        .await
        .unwrap();

    assert_eq!(written, WriteOutcome::Written);
    assert_eq!(conflict, WriteOutcome::Conflict);
    assert!(store.get(&next.state.game_id).await.unwrap().is_some());
    assert!(store
        .get(&stale_next.state.game_id)
        .await
        .unwrap()
        .is_none());
    let found = store
        .match_for_game(&next.state.game_id)
        .await
        .unwrap()
        .expect("the match of the second game");
    assert_eq!(found.version, stored.version + 1);
    assert_eq!(found.state.games.len(), 2);
    remove(&advanced).await;
}
