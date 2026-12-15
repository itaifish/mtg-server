use super::{constant_time_eq, PlayerTokens, TOKEN_BYTES};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const HEX_CHARS_PER_BYTE: usize = 2;

fn holder<'a>(tokens: &'a PlayerTokens, token: &str) -> Option<&'a str> {
    tokens.player_for(token).map(String::as_str)
}

#[test]
fn issued_token_identifies_its_player() {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let bob_token = tokens.issue(BOB);

    assert_eq!(holder(&tokens, &alice_token), Some(ALICE));
    assert_eq!(holder(&tokens, &bob_token), Some(BOB));
}

#[test]
fn token_is_long_hex_and_differs_per_player() {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let bob_token = tokens.issue(BOB);

    assert_eq!(alice_token.len(), TOKEN_BYTES * HEX_CHARS_PER_BYTE);
    assert!(alice_token.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(alice_token, bob_token);
}

#[test]
fn unknown_and_empty_tokens_identify_nobody() {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let truncated = &alice_token[..alice_token.len() - 1];

    assert_eq!(holder(&tokens, ""), None);
    assert_eq!(holder(&tokens, ALICE), None);
    assert_eq!(holder(&tokens, truncated), None);
    assert_eq!(holder(&PlayerTokens::default(), &alice_token), None);
}

#[test]
fn revoked_token_identifies_nobody() {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);
    let bob_token = tokens.issue(BOB);

    tokens.revoke(ALICE);

    assert_eq!(holder(&tokens, &alice_token), None);
    assert_eq!(holder(&tokens, &bob_token), Some(BOB));
}

#[test]
fn reissue_replaces_the_earlier_token() {
    let mut tokens = PlayerTokens::default();
    let first = tokens.issue(ALICE);
    let second = tokens.issue(ALICE);

    assert_eq!(holder(&tokens, &first), None);
    assert_eq!(holder(&tokens, &second), Some(ALICE));
}

#[test]
fn tokens_survive_a_json_round_trip() {
    let mut tokens = PlayerTokens::default();
    let alice_token = tokens.issue(ALICE);

    let json = serde_json::to_value(&tokens).unwrap();
    let restored: PlayerTokens = serde_json::from_value(json).unwrap();

    assert_eq!(holder(&restored, &alice_token), Some(ALICE));
}

#[test]
fn constant_time_eq_matches_slice_equality() {
    assert!(constant_time_eq(b"abc", b"abc"));
    assert!(constant_time_eq(b"", b""));
    assert!(!constant_time_eq(b"abc", b"abd"));
    assert!(!constant_time_eq(b"abc", b"ab"));
    assert!(!constant_time_eq(b"", b"a"));
}
