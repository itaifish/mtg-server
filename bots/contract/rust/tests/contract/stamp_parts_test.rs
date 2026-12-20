//! The part table in the stamp. A request names a candidate's mode or
//! ability by its `card_parts.csv` row, so every reader accepts a part table
//! that is a prefix of its table and rejects one whose rows are numbered
//! another way.

use mtg_bots_contract::constants::{stamp_key, FEATURES_VERSION};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::{TableStamp, Tables};
use mtg_bots_contract::shard::ShardReader;
use mtg_bots_contract::stamp::Stamp;

use crate::shard_test::shard_with;

/// A part table with the two reserved rows and some parts.
const OLDER_PARTS: usize = 10;

fn older_parts() -> TableStamp {
    Tables::embedded()
        .parts
        .prefix_stamp(OLDER_PARTS)
        .expect("the table has more rows")
}

/// A stamp whose part rows are in another order: the row count of the
/// prefix with the hash of the whole table.
fn renumbered_parts() -> TableStamp {
    TableStamp {
        sha256: Stamp::local().card_parts.sha256,
        ..older_parts()
    }
}

fn with_parts(card_parts: TableStamp) -> Stamp {
    Stamp {
        card_parts,
        ..Stamp::local()
    }
}

#[test]
fn a_prefix_part_table_is_accepted_and_a_renumbered_one_is_not() {
    let tables = Tables::embedded();
    assert!(with_parts(older_parts()).check(tables).is_ok());
    assert!(matches!(
        with_parts(renumbered_parts()).check(tables),
        Err(ContractError::TableMismatch {
            file: "card_parts.csv"
        })
    ));
}

#[test]
fn a_part_table_with_more_rows_than_the_build_is_rejected() {
    let tables = Tables::embedded();
    let newer = TableStamp {
        rows: tables.parts.len() + 1,
        ..Stamp::local().card_parts
    };
    assert!(matches!(
        with_parts(newer).check(tables),
        Err(ContractError::NewerTable { .. })
    ));
}

#[test]
fn a_checkpoint_with_fewer_part_rows_serves_and_a_renumbered_one_does_not() {
    let tables = Tables::embedded();
    let local = Stamp::local();
    assert!(with_parts(older_parts()).serves(&local, tables).is_ok());
    assert!(local.serves(&with_parts(older_parts()), tables).is_ok());
    assert!(matches!(
        with_parts(renumbered_parts()).serves(&local, tables),
        Err(ContractError::TableMismatch {
            file: "card_parts.csv"
        })
    ));
}

/// The rows of a part table from another features version may be in
/// another order, so the reader does not check them, and the service does
/// not serve them.
#[test]
fn parts_from_another_features_version_pass_the_reader_but_do_not_serve() {
    let tables = Tables::embedded();
    let foreign = Stamp {
        features_version: FEATURES_VERSION + 1,
        ..with_parts(renumbered_parts())
    };
    assert!(foreign.check(tables).is_ok());
    assert!(foreign.serves(&Stamp::local(), tables).is_err());
}

fn shard_of(parts: &TableStamp) -> Vec<u8> {
    shard_with(&[
        (stamp_key::CARD_PARTS_ROWS, parts.rows.to_string()),
        (stamp_key::CARD_PARTS_SHA256, parts.sha256.clone()),
    ])
}

#[test]
fn a_shard_with_a_prefix_part_table_is_read_and_a_renumbered_one_is_rejected() {
    assert!(ShardReader::new(shard_of(&older_parts()).as_slice()).is_ok());
    assert!(matches!(
        ShardReader::new(shard_of(&renumbered_parts()).as_slice()).err(),
        Some(ContractError::TableMismatch {
            file: "card_parts.csv"
        })
    ));
}
