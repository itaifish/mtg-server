//! A request names each candidate's mode or ability by its `card_parts.csv`
//! row, so the service serves a request when the checkpoint's part table and
//! the request's are both prefixes of the build's table, and rejects one whose
//! part rows are numbered another way.

use mtg_bot::infer::error::LoadError;
use mtg_bots_contract::ids::{TableStamp, Tables};
use mtg_bots_contract::stamp::Stamp;
use mtg_bots_contract::ContractError;
use tonic::Code;

use crate::serve_stamp_test::serve_one;
use crate::stamp_test::rejection;

/// A part table with the two reserved rows and some parts.
const OLDER_PARTS: usize = 10;

fn older_parts() -> Stamp {
    Stamp {
        card_parts: Tables::embedded()
            .parts
            .prefix_stamp(OLDER_PARTS)
            .expect("the table has more rows"),
        ..Stamp::local()
    }
}

/// The row count of a prefix with the hash of the whole table.
fn renumbered_parts() -> Stamp {
    Stamp {
        card_parts: TableStamp {
            rows: OLDER_PARTS,
            sha256: Stamp::local().card_parts.sha256,
        },
        ..Stamp::local()
    }
}

#[tokio::test]
async fn a_checkpoint_with_fewer_part_rows_serves() {
    assert_eq!(serve_one(older_parts(), &Stamp::local()).await, Ok(1));
}

#[tokio::test]
async fn a_request_with_fewer_part_rows_serves() {
    assert_eq!(serve_one(Stamp::local(), &older_parts()).await, Ok(1));
}

#[tokio::test]
async fn a_checkpoint_with_renumbered_parts_is_rejected() {
    let error = rejection(&renumbered_parts().pairs()).await;
    assert!(
        matches!(
            error,
            LoadError::Contract(ContractError::TableMismatch {
                file: "card_parts.csv"
            })
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn a_request_with_renumbered_parts_is_rejected() {
    assert_eq!(
        serve_one(Stamp::local(), &renumbered_parts()).await,
        Err(Code::InvalidArgument)
    );
}
