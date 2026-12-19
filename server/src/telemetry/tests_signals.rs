use std::sync::Arc;

use mtg_server_sdk::error::SubmitActionError;
use tracing::{error, info, subscriber};

use mtg_engine::engine::actions::ActionError;

use super::metrics::{DATABASE_ERRORS, UNIMPLEMENTED_HITS};
use super::signals::{collect, Signal, SIGNAL_MESSAGES};
use super::test_support::{signal_subscriber, CapturingSink, TEST_STAGE};
use crate::conversions::Convert;

/// The files that log the signal messages.
const SIGNAL_SOURCES: [&str; 2] = [
    include_str!("../handler_helpers.rs"),
    include_str!("../db.rs"),
];

#[test]
fn every_signal_message_is_still_logged_somewhere() {
    for (message, signal) in SIGNAL_MESSAGES {
        let quoted = format!("\"{message}");
        assert!(
            SIGNAL_SOURCES.iter().any(|source| source.contains(&quoted)),
            "no source logs {message:?} for {signal:?}"
        );
    }
}

#[test]
fn every_signal_has_a_message() {
    for signal in Signal::ALL {
        assert!(
            SIGNAL_MESSAGES.iter().any(|(_, listed)| *listed == signal),
            "{signal:?}"
        );
    }
}

#[test]
fn a_formatted_message_matches_by_prefix() {
    assert_eq!(
        Signal::from_message("postgres connection error: connection reset"),
        Some(Signal::DatabaseError)
    );
}

#[test]
fn other_messages_are_not_signals() {
    assert_eq!(Signal::from_message("player joined"), None);
    assert_eq!(Signal::from_message("stored game could not be read"), None);
}

#[tokio::test]
async fn signals_logged_inside_a_request_are_counted_into_it() {
    let sink = Arc::new(CapturingSink::default());
    let _guard = subscriber::set_default(signal_subscriber(sink.clone()));

    let ((), counts) = collect(async {
        info!("game changed during the request, retrying");
        info!("game changed during the request, retrying");
        error!("store error");
        info!("player joined");
    })
    .await;

    assert_eq!(counts.get(Signal::VersionConflictRetry), 2);
    assert_eq!(counts.get(Signal::DatabaseError), 1);
    assert_eq!(counts.get(Signal::Unimplemented), 0);
    assert!(sink.records().is_empty());
}

#[tokio::test]
async fn an_unimplemented_action_error_counts_as_a_hit() {
    let sink = Arc::new(CapturingSink::default());
    let _guard = subscriber::set_default(signal_subscriber(sink));

    let (_, counts) = collect(async {
        SubmitActionError::convert(ActionError::Unimplemented("the cost X".into()))
    })
    .await;

    assert_eq!(counts.get(Signal::Unimplemented), 1);
}

#[test]
fn a_signal_outside_any_request_is_emitted_alone() {
    let sink = Arc::new(CapturingSink::default());
    let _guard = subscriber::set_default(signal_subscriber(sink.clone()));

    error!("postgres connection error: connection reset");

    let records = sink.records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["Stage"], TEST_STAGE);
    assert_eq!(records[0][DATABASE_ERRORS.name], 1.0);
    assert!(records[0].get(UNIMPLEMENTED_HITS.name).is_none());
}
