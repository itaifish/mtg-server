use super::GameSeed;

const PINNED_SEED: u64 = 1234;

#[test]
fn pinned_seed_is_used_for_every_game() {
    let seed = GameSeed::parse(Some("1234")).unwrap();

    assert!(seed.is_pinned());
    assert_eq!(seed.next_seed(), PINNED_SEED);
    assert_eq!(seed.next_seed(), PINNED_SEED);
}

#[test]
fn surrounding_whitespace_is_ignored() {
    let seed = GameSeed::parse(Some(" 1234\n")).unwrap();

    assert_eq!(seed.next_seed(), PINNED_SEED);
}

#[test]
fn unset_variable_gives_a_fresh_seed_per_game() {
    let seed = GameSeed::parse(None).unwrap();

    assert!(!seed.is_pinned());
    // Two random u64 values are equal once in 2^64 runs.
    assert_ne!(seed.next_seed(), seed.next_seed());
}

#[test]
fn a_value_that_is_not_a_u64_is_an_error() {
    for invalid in ["", "abc", "-1", "1.5", "18446744073709551616"] {
        assert!(GameSeed::parse(Some(invalid)).is_err(), "{invalid:?}");
    }
}
