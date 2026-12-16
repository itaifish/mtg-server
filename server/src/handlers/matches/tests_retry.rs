use std::sync::atomic::{AtomicUsize, Ordering};

use super::retried;

const ATTEMPTS: usize = 2;

/// An operation that fails its first `failures` calls and counts every call.
async fn run(failures: usize, calls: &AtomicUsize) -> Result<usize, anyhow::Error> {
    retried(ATTEMPTS, || async {
        let call = calls.fetch_add(1, Ordering::SeqCst) + 1;
        if call <= failures {
            anyhow::bail!("call {call} failed");
        }
        Ok(call)
    })
    .await
}

#[tokio::test]
async fn a_success_is_not_run_again() {
    let calls = AtomicUsize::new(0);

    assert_eq!(run(0, &calls).await.unwrap(), 1);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn one_failure_is_followed_by_a_second_attempt() {
    let calls = AtomicUsize::new(0);

    assert_eq!(run(1, &calls).await.unwrap(), 2);
}

#[tokio::test]
async fn the_last_failure_is_returned_once_the_attempts_run_out() {
    let calls = AtomicUsize::new(0);

    let error = run(ATTEMPTS, &calls).await.unwrap_err();

    assert_eq!(error.to_string(), "call 2 failed");
    assert_eq!(calls.load(Ordering::SeqCst), ATTEMPTS);
}
