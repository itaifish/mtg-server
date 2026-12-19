use std::time::{Duration, Instant};

use mtg_engine::deck::format::Format;
use mtg_engine::game::state::{GameState, GameStatus, Player};

use super::cache::GameCache;
use super::StoredGame;
use crate::player_tokens::PlayerTokens;

const TTL: Duration = Duration::from_secs(60);
const CAPACITY: usize = 2;
const TEST_RNG_SEED: u64 = 7;

fn game(game_id: &str, version: i64) -> StoredGame {
    let state = GameState::new(
        game_id,
        "Cached",
        vec![Player::new("alice", "Alice")],
        TEST_RNG_SEED,
    );
    StoredGame {
        version,
        ..StoredGame::new(state, PlayerTokens::default(), Format::Standard)
    }
}

#[test]
fn a_cached_game_is_returned_before_its_ttl() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);

    let cached = cache.get("a", start + TTL).expect("game is still cached");

    assert_eq!(cached.state.game_id, "a");
}

#[test]
fn a_game_unused_past_its_ttl_is_dropped() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);

    assert!(cache
        .get("a", start + TTL + Duration::from_secs(1))
        .is_none());
    assert_eq!(cache.len(), 0);
}

#[test]
fn reading_a_game_restarts_its_ttl() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);

    assert!(cache.get("a", start + TTL).is_some());

    assert!(cache.get("a", start + TTL + TTL).is_some());
}

#[test]
fn the_least_recently_used_game_goes_when_the_cache_is_full() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);
    cache.put(game("b", 0), start + Duration::from_secs(1));
    cache.get("a", start + Duration::from_secs(2));

    cache.put(game("c", 0), start + Duration::from_secs(3));

    assert_eq!(cache.len(), CAPACITY);
    assert!(cache.get("b", start + Duration::from_secs(3)).is_none());
    assert!(cache.get("a", start + Duration::from_secs(3)).is_some());
    assert!(cache.get("c", start + Duration::from_secs(3)).is_some());
}

#[test]
fn expired_games_go_first_when_another_is_added() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);

    cache.put(game("b", 0), start + TTL + Duration::from_secs(1));

    assert_eq!(cache.len(), 1);
}

#[test]
fn a_finished_game_is_not_cached_and_drops_its_older_copy() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);
    let mut finished = game("a", 1);
    finished.state.status = GameStatus::Finished;

    cache.put(finished, start);

    assert!(cache.get("a", start).is_none());
}

#[test]
fn an_older_version_never_replaces_a_newer_one() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 3), start);

    cache.put(game("a", 2), start);

    assert_eq!(cache.get("a", start).unwrap().version, 3);
}

#[test]
fn a_newer_version_replaces_the_cached_one() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 2), start);

    cache.put(game("a", 3), start);

    assert_eq!(cache.get("a", start).unwrap().version, 3);
}

#[test]
fn a_removed_game_is_gone() {
    let start = Instant::now();
    let mut cache = GameCache::new(TTL, CAPACITY);
    cache.put(game("a", 0), start);

    cache.remove("a");

    assert!(cache.get("a", start).is_none());
}
