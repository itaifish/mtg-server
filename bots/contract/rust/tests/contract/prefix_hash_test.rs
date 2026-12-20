use mtg_bots_contract::ids::{sha256_hex, Tables};
use mtg_bots_contract::prefix_hash::PrefixHashes;

const TEXT: &str = "id,name\n0,a\n1,b\n2,c\n";
const HEADER_AND_TWO_ROWS: &str = "id,name\n0,a\n1,b\n";
const ROWS: usize = 3;
const PREFIX_ROWS: usize = 2;
const OLDER_ROWS: usize = 10;

#[test]
fn a_prefix_hash_is_the_hash_of_the_header_and_those_rows() {
    let hashes = PrefixHashes::new(TEXT, ROWS, &sha256_hex(TEXT.as_bytes()));
    assert_eq!(
        hashes.sha256(PREFIX_ROWS),
        sha256_hex(HEADER_AND_TWO_ROWS.as_bytes())
    );
    assert_eq!(hashes.sha256(ROWS), sha256_hex(TEXT.as_bytes()));
}

#[test]
fn each_row_count_is_hashed_once() {
    let hashes = PrefixHashes::new(TEXT, ROWS, &sha256_hex(TEXT.as_bytes()));
    assert_eq!(hashes.memoized(), 1, "the lock seeds the whole table");
    let first = hashes.sha256(PREFIX_ROWS);
    assert_eq!(hashes.memoized(), 2);
    assert_eq!(hashes.sha256(PREFIX_ROWS), first);
    assert_eq!(hashes.memoized(), 2);
}

#[test]
fn a_feature_table_prefix_is_stable() {
    let features = &Tables::embedded().features;
    assert_eq!(
        features.prefix_stamp(OLDER_ROWS).expect("a prefix"),
        features.prefix_stamp(OLDER_ROWS).expect("a prefix")
    );
}
