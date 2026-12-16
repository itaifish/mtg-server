use uuid::Uuid;

use super::write::{step_after, Step, Unlanded, WriteId};
use super::WriteOutcome;
use crate::reconnect::Sent;

const ONE_ROW: u64 = 1;
const NO_ROWS: u64 = 0;

#[test]
fn a_written_row_finishes_the_write() {
    assert_eq!(
        step_after(Sent::Replied(ONE_ROW), false),
        Step::Finish(WriteOutcome::Written)
    );
    assert_eq!(
        step_after(Sent::Replied(ONE_ROW), true),
        Step::Finish(WriteOutcome::Written)
    );
}

#[test]
fn no_rows_on_the_first_send_is_a_conflict() {
    assert_eq!(
        step_after(Sent::Replied(NO_ROWS), false),
        Step::Finish(WriteOutcome::Conflict)
    );
}

#[test]
fn no_rows_after_a_lost_reply_checks_whether_the_lost_send_landed() {
    assert_eq!(
        step_after(Sent::Replied(NO_ROWS), true),
        Step::Confirm {
            otherwise: Unlanded::Finish(WriteOutcome::Conflict)
        }
    );
}

#[test]
fn a_lost_reply_checks_whether_the_write_landed_before_resending() {
    for earlier_reply_lost in [false, true] {
        assert_eq!(
            step_after(Sent::ReplyLost, earlier_reply_lost),
            Step::Confirm {
                otherwise: Unlanded::Resend
            }
        );
    }
}

#[test]
fn every_write_gets_a_distinct_uuid() {
    let first = WriteId::new();
    let second = WriteId::new();

    assert_ne!(first, second);
    assert!(Uuid::parse_str(first.as_str()).is_ok());
}
