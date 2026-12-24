use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use tokio::task::JoinSet;

use super::slots::DecisionSlots;

const SLOTS: usize = 2;
const DECISIONS: usize = 12;
/// Long enough that the decisions overlap when nothing limits them.
const DECISION_TIME: Duration = Duration::from_millis(20);

#[derive(Default)]
struct Overlap {
    now: AtomicUsize,
    most: AtomicUsize,
}

impl Overlap {
    fn decide(&self) {
        let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
        self.most.fetch_max(now, Ordering::SeqCst);
        sleep(DECISION_TIME);
        self.now.fetch_sub(1, Ordering::SeqCst);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn no_more_decisions_run_at_once_than_there_are_slots() {
    let slots = DecisionSlots::new(SLOTS);
    let overlap = Arc::new(Overlap::default());
    let mut decisions = JoinSet::new();

    for _ in 0..DECISIONS {
        let slots = slots.clone();
        let overlap = Arc::clone(&overlap);
        decisions.spawn(async move { slots.run(move || overlap.decide()).await });
    }
    let finished = decisions.join_all().await;

    assert_eq!(finished.len(), DECISIONS);
    assert!(finished.iter().all(Result::is_ok));
    assert_eq!(overlap.most.load(Ordering::SeqCst), SLOTS);
}
