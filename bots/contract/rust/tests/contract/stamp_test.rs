use std::collections::HashMap;

use mtg_bots_contract::constants::{stamp_key, ENCODER_VERSION, SCHEMA_VERSION};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::spec::spec;
use mtg_bots_contract::stamp::Stamp;

const OLDER_ROWS: usize = 10;

fn as_map(stamp: &Stamp) -> HashMap<&'static str, String> {
    stamp.pairs().into_iter().collect()
}

#[test]
fn the_stamp_keys_match_schema_json() {
    let keys: Vec<&str> = Stamp::local()
        .pairs()
        .into_iter()
        .map(|(key, _)| key)
        .collect();
    assert_eq!(keys, spec().stamp);
}

#[test]
fn the_local_stamp_round_trips_and_checks() {
    let local = Stamp::local();
    assert_eq!(
        (local.schema_version, local.encoder_version),
        (SCHEMA_VERSION, ENCODER_VERSION)
    );
    let map = as_map(&local);
    let read = Stamp::read(|key| map.get(key).map(String::as_str)).expect("parses");
    assert_eq!(read, local);
    assert!(read.check(Tables::embedded()).is_ok());
}

#[test]
fn an_older_card_table_is_accepted_and_a_renumbered_one_is_not() {
    let tables = Tables::embedded();
    let older = Stamp {
        card_table: tables
            .cards
            .table()
            .prefix_stamp(OLDER_ROWS)
            .expect("a prefix"),
        ..Stamp::local()
    };
    assert!(older.check(tables).is_ok());
    let mut renumbered = older.clone();
    renumbered.card_table.sha256 = Stamp::local().card_table.sha256;
    assert!(matches!(
        renumbered.check(tables),
        Err(ContractError::TableMismatch { .. })
    ));
}

#[test]
fn a_missing_or_bad_key_fails() {
    let mut map = as_map(&Stamp::local());
    map.insert(stamp_key::CARD_TABLE_ROWS, "many".to_owned());
    assert!(matches!(
        Stamp::read(|key| map.get(key).map(String::as_str)),
        Err(ContractError::BadMetadata { .. })
    ));
    map.remove(stamp_key::CARD_TABLE_ROWS);
    assert!(matches!(
        Stamp::read(|key| map.get(key).map(String::as_str)),
        Err(ContractError::MissingMetadata(stamp_key::CARD_TABLE_ROWS))
    ));
}
