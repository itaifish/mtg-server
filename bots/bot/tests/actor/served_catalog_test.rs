//! An actor plays the checkpoint the inference service serves, not the one
//! `latest.json` names.

use std::collections::VecDeque;
use std::time::Duration;

use mtg_bot::catalog::{Catalog, Checkpoints, FixedCatalog};
use mtg_bot::policy::PolicyError;
use mtg_bot::served_catalog::{ServedCatalog, ServedLatest};
use mtg_bots_contract::episode::CheckpointId;

const RUN_ID: &str = "served-run";
const PUBLISHED: u64 = 9;
const SERVED: u64 = 8;
const PAST: u64 = 2;
const DOWN: &str = "the service is down";

fn checkpoint(update: u64) -> CheckpointId {
    CheckpointId::new(RUN_ID, update).expect("the run id is not empty")
}

/// Answers each read with the next reply.
struct Replies(VecDeque<Result<Option<CheckpointId>, PolicyError>>);

impl ServedLatest for Replies {
    fn served_latest(&mut self) -> Result<Option<CheckpointId>, PolicyError> {
        self.0
            .pop_front()
            .expect("the test gives a reply for each read")
    }
}

fn catalog(
    replies: impl IntoIterator<Item = Result<Option<CheckpointId>, PolicyError>>,
) -> ServedCatalog<FixedCatalog, Replies> {
    let store = FixedCatalog(Checkpoints {
        latest: Some(checkpoint(PUBLISHED)),
        past: vec![checkpoint(PAST)],
    });
    ServedCatalog::new(
        store,
        Replies(replies.into_iter().collect()),
        Duration::ZERO,
    )
}

#[test]
fn the_latest_is_the_served_checkpoint_and_the_past_pool_comes_from_the_store() {
    let mut catalog = catalog([Ok(Some(checkpoint(SERVED)))]);
    let checkpoints = catalog.checkpoints().expect("the catalog reads");
    assert_eq!(checkpoints.latest, Some(checkpoint(SERVED)));
    assert_eq!(checkpoints.past, vec![checkpoint(PAST)]);
}

#[test]
fn a_service_that_serves_nothing_leaves_no_latest() {
    let mut catalog = catalog([Ok(None)]);
    assert_eq!(
        catalog.checkpoints().expect("the catalog reads").latest,
        None
    );
}

#[test]
fn a_failed_read_keeps_the_last_served_checkpoint() {
    let mut catalog = catalog([
        Ok(Some(checkpoint(SERVED))),
        Err(PolicyError::Remote(DOWN.to_owned())),
    ]);
    catalog.checkpoints().expect("the first read works");
    let checkpoints = catalog
        .checkpoints()
        .expect("the second read keeps the cache");
    assert_eq!(checkpoints.latest, Some(checkpoint(SERVED)));
}
