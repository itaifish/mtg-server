use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

use super::locks::GameLocks;

const WRITERS: usize = 20;
const HOLD: Duration = Duration::from_millis(1);
const WAIT: Duration = Duration::from_millis(50);

#[tokio::test]
async fn requests_for_one_game_never_overlap() {
    let locks = Arc::new(GameLocks::default());
    let inside = Arc::new(AtomicUsize::new(0));
    let most_inside = Arc::new(AtomicUsize::new(0));
    let mut writers = JoinSet::new();

    for _ in 0..WRITERS {
        let (locks, inside, most_inside) = (locks.clone(), inside.clone(), most_inside.clone());
        writers.spawn(async move {
            let _guard = locks.lock("game").await;
            let now = inside.fetch_add(1, Ordering::SeqCst) + 1;
            most_inside.fetch_max(now, Ordering::SeqCst);
            sleep(HOLD).await;
            inside.fetch_sub(1, Ordering::SeqCst);
        });
    }
    while writers.join_next().await.is_some() {}

    assert_eq!(most_inside.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn different_games_do_not_wait_for_each_other() {
    let locks = GameLocks::default();
    let _first = locks.lock("a").await;

    assert!(timeout(WAIT, locks.lock("b")).await.is_ok());
}

#[tokio::test]
async fn a_lock_nobody_holds_or_waits_for_is_dropped() {
    let locks = GameLocks::default();

    drop(locks.lock("a").await);

    assert_eq!(locks.len(), 0);
}

#[tokio::test]
async fn a_lock_stays_while_another_request_waits_for_it() {
    let locks = Arc::new(GameLocks::default());
    let first = locks.lock("a").await;
    let waiter = {
        let locks = locks.clone();
        tokio::spawn(async move {
            let _guard = locks.lock("a").await;
        })
    };
    sleep(HOLD).await;

    drop(first);
    assert_eq!(locks.len(), 1);
    waiter.await.unwrap();

    assert_eq!(locks.len(), 0);
}
