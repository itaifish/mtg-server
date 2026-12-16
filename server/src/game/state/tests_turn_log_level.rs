use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::{registry, Layer};

use super::tests_helper::two_player_game;

const STEPS_IN_A_TURN: usize = 12;

/// Counts the events at INFO or a more severe level.
#[derive(Clone, Default)]
struct InfoCounter(Arc<AtomicUsize>);

impl<S: Subscriber> Layer<S> for InfoCounter {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        if *event.metadata().level() <= Level::INFO {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

// A production task logs at INFO, and every game passes through each step,
// so the steps log at DEBUG.
#[test]
fn advancing_through_steps_and_turns_logs_nothing_at_info() {
    let counter = InfoCounter::default();
    let subscriber = registry().with(counter.clone());
    let mut state = two_player_game();

    tracing::subscriber::with_default(subscriber, || {
        for _ in 0..STEPS_IN_A_TURN * 2 {
            state.advance_phase();
        }
    });

    assert_eq!(counter.0.load(Ordering::SeqCst), 0);
}
