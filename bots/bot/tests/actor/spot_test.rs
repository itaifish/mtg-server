use std::net::TcpListener;
use std::thread::sleep;
use std::time::{Duration, Instant};

use mtg_bot::spot::{spot_notice, watch_spot_notice, StopFlag};

use crate::support::fake_imds;

const NOTICE: &str = "200 OK";
const NO_NOTICE: &str = "404 Not Found";
const POLL: Duration = Duration::from_millis(20);
const PATIENCE: Duration = Duration::from_secs(5);

#[test]
fn a_spot_notice_is_read_through_an_imdsv2_token() {
    assert_eq!(spot_notice(&fake_imds(NOTICE)), Some(true));
    assert_eq!(spot_notice(&fake_imds(NO_NOTICE)), Some(false));
}

#[test]
fn an_unreachable_metadata_service_reports_nothing() {
    let unused = TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .expect("a free port");
    assert_eq!(spot_notice(&unused.to_string()), None);
}

#[test]
fn the_watcher_sets_the_stop_flag_on_a_notice() {
    let flag = StopFlag::default();
    watch_spot_notice(&flag, fake_imds(NOTICE), POLL);
    let started = Instant::now();
    while !flag.requested() && started.elapsed() < PATIENCE {
        sleep(POLL);
    }
    assert!(flag.requested());
}

#[test]
fn the_watcher_leaves_the_flag_alone_without_a_notice() {
    let flag = StopFlag::default();
    watch_spot_notice(&flag, fake_imds(NO_NOTICE), POLL);
    sleep(POLL * 10);
    assert!(!flag.requested());
    flag.request();
}
