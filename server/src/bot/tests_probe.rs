//! A policy is offered only after it chose a candidate of the probe row.

use std::path::Path;
use std::sync::Arc;

use super::availability::{BotOpponent, LoadPolicy, Unavailable};
use super::policy::SeatPolicy;
use super::probe::{probe_row, probed, ProbeError};
use super::tests_support::{Counting, FailingPolicy, RowHashPolicy, UnlistedPolicy};

/// A file that exists. The stub loader never reads it.
const MODEL_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
const PROBE_DECISIONS: usize = 1;

/// A model file that loads into a policy that fails every decision.
fn loads_a_policy_that_cannot_decide(_path: &Path) -> Result<Arc<dyn SeatPolicy>, String> {
    let policy: Arc<dyn SeatPolicy> =
        Arc::new(probed(FailingPolicy).map_err(|error| error.to_string())?);
    Ok(policy)
}

const CANNOT_DECIDE: Option<LoadPolicy> = Some(loads_a_policy_that_cannot_decide);

#[test]
fn a_policy_that_decides_the_probe_row_is_loaded() {
    let policy = probed(Counting::new(RowHashPolicy)).expect("the policy decides");

    assert_eq!(policy.rows(), PROBE_DECISIONS);
}

#[test]
fn a_policy_that_fails_the_probe_decision_is_not_loaded() {
    let refused = probed(FailingPolicy).err();

    assert!(
        matches!(refused, Some(ProbeError::Policy(_))),
        "{refused:?}"
    );
}

#[test]
fn a_policy_that_chooses_no_listed_candidate_is_not_loaded() {
    let listed = probe_row().expect("a valid row").candidates().len();

    let refused = probed(UnlistedPolicy).err();

    let Some(ProbeError::Unlisted { chosen, listed: of }) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!((chosen, of), (listed, listed));
}

#[test]
fn a_model_that_loads_but_cannot_decide_is_a_failed_load() {
    let offered = BotOpponent::configured(Some(MODEL_PATH), CANNOT_DECIDE);

    assert_eq!(offered.unavailable(), Some(Unavailable::LoadFailed));
}
