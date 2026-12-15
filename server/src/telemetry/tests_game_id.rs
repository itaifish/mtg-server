use uuid::Uuid;

use super::game_id::game_id_from_path;

const GAME_ID: &str = "0b6f1d5c-8f1e-4c35-9a59-4b8a0d6d1a2e";

#[test]
fn game_paths_yield_the_game_id() {
    let expected = Uuid::parse_str(GAME_ID).unwrap();
    for path in [
        format!("/games/{GAME_ID}"),
        format!("/games/{GAME_ID}/actions"),
        format!("/games/{GAME_ID}/legal-actions"),
    ] {
        assert_eq!(game_id_from_path(&path), Some(expected), "{path}");
    }
}

#[test]
fn other_paths_yield_none() {
    for path in [
        "/",
        "/ping",
        "/games",
        "/games/not-a-uuid/join",
        "/cards/0b6f1d5c-8f1e-4c35-9a59-4b8a0d6d1a2e/image",
    ] {
        assert_eq!(game_id_from_path(path), None, "{path}");
    }
}
