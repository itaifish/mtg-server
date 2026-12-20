//! How a decision that does not encode is counted. The table gives such a
//! game up like any other error, so both seats' episodes are dropped.

use mtg_bots_contract::vocab::{DecisionKind, Seat};
use mtg_encode::EncodeError;
use mtg_env::{EnvFault, FaultContext};

use super::{Failure, GameError};

const TOO_MANY_TOKENS: usize = 600;

fn context() -> FaultContext {
    FaultContext {
        seat: Seat::Draw,
        card: None,
        decision: DecisionKind::ChooseObjects,
    }
}

fn encode_fault(overflow: bool) -> GameError {
    GameError::Fault(EnvFault::Encode {
        context: context(),
        reason: String::new(),
        overflow,
    })
}

#[test]
fn an_overflow_counts_as_an_overflow() {
    let error = GameError::Encode(EncodeError::TokenOverflow {
        tokens: TOO_MANY_TOKENS,
    });
    assert_eq!(error.failure(), Failure::EncoderOverflow);
    assert_eq!(encode_fault(true).failure(), Failure::EncoderOverflow);
}

#[test]
fn a_point_that_does_not_encode_for_another_reason_counts_as_a_bug() {
    assert_eq!(encode_fault(false).failure(), Failure::Bug);
}

#[test]
fn other_faults_count_as_environment_faults() {
    let refusal = GameError::Fault(EnvFault::Refusal {
        context: context(),
        message: String::new(),
    });
    assert_eq!(refusal.failure(), Failure::EnvFault);
}
