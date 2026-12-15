use super::redact::is_sensitive;

#[test]
fn secrets_hidden_zones_and_card_names_are_sensitive() {
    for name in [
        "token",
        "player_token",
        "playerToken",
        "x-player-token",
        "tokens",
        "db_secret",
        "password",
        "hand",
        "hand_cards",
        "library",
        "deck",
        "decklist",
        "sideboard",
        "card",
        "card_name",
        "cardName",
        "cards",
    ] {
        assert!(is_sensitive(name), "{name} should be redacted");
    }
}

#[test]
fn ids_and_request_details_are_not_sensitive() {
    for name in [
        "message",
        "request_id",
        "game_id",
        "player_id",
        "operation",
        "status",
        "latency_ms",
        "error",
        "handler",
        "reason",
        "all_passed",
        "version",
    ] {
        assert!(!is_sensitive(name), "{name} should be logged");
    }
}
