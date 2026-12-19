//! When an actor stops: SIGTERM or SIGINT, or a Spot interruption notice
//! from the instance metadata service. The actor then starts no new game,
//! finishes the games in flight for up to its drain time, and flushes its
//! open shard. The host also stops the container with SIGTERM on a notice,
//! so the metadata poll only buys the actor time.

use std::io::{BufRead, BufReader, Read, Result as IoResult, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tokio::runtime::Builder;
use tokio::signal::unix::{signal, SignalKind};

/// IMDSv2 (EC2 user guide, "Use the Instance Metadata Service").
pub mod imds {
    use std::time::Duration;

    pub const HOST: &str = "169.254.169.254:80";
    pub const TOKEN_PATH: &str = "/latest/api/token";
    pub const TOKEN_TTL_HEADER: &str = "X-aws-ec2-metadata-token-ttl-seconds";
    pub const TOKEN_HEADER: &str = "X-aws-ec2-metadata-token";
    pub const TOKEN_TTL_SECONDS: u32 = 300;
    /// 200 with a JSON body once a notice is out, 404 before.
    pub const SPOT_ACTION_PATH: &str = "/latest/meta-data/spot/instance-action";
    /// The spec polls every 5 seconds. A notice comes 2 minutes ahead.
    pub const POLL_INTERVAL: Duration = Duration::from_secs(5);
    pub const TIMEOUT: Duration = Duration::from_secs(1);
}

const HTTP_OK: u16 = 200;

/// Set once the actor should stop. Cheap to clone and to check.
#[derive(Debug, Clone, Default)]
pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Sets `flag` on SIGTERM or SIGINT, from a background thread.
pub fn stop_on_signals(flag: &StopFlag) -> IoResult<()> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let mut terminate = runtime.block_on(async { signal(SignalKind::terminate()) })?;
    let mut interrupt = runtime.block_on(async { signal(SignalKind::interrupt()) })?;
    let flag = flag.clone();
    thread::spawn(move || {
        runtime.block_on(async {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
        });
        tracing::info!("stop signal received; finishing the games in flight");
        flag.request();
    });
    Ok(())
}

fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    header: (&str, &str),
) -> Option<(u16, String)> {
    let mut stream = TcpStream::connect_timeout(&addr, imds::TIMEOUT).ok()?;
    stream.set_read_timeout(Some(imds::TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(imds::TIMEOUT)).ok()?;
    let (name, value) = header;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\n{name}: {value}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut reader = BufReader::new(stream);
    let mut status = String::new();
    reader.read_line(&mut status).ok()?;
    let code: u16 = status.split_whitespace().nth(1)?.parse().ok()?;
    let mut line = String::new();
    while reader.read_line(&mut line).ok()? > 2 {
        line.clear();
    }
    let mut body = String::new();
    reader.read_to_string(&mut body).ok()?;
    Some((code, body))
}

/// Whether the metadata service at `host` reports a Spot interruption.
/// `None` when the service cannot be reached, as off EC2.
pub fn spot_notice(host: &str) -> Option<bool> {
    let addr = host.to_socket_addrs().ok()?.next()?;
    let ttl = imds::TOKEN_TTL_SECONDS.to_string();
    let (code, token) = request(
        addr,
        "PUT",
        imds::TOKEN_PATH,
        (imds::TOKEN_TTL_HEADER, &ttl),
    )?;
    if code != HTTP_OK {
        return None;
    }
    let (code, _) = request(
        addr,
        "GET",
        imds::SPOT_ACTION_PATH,
        (imds::TOKEN_HEADER, token.trim()),
    )?;
    Some(code == HTTP_OK)
}

/// Polls `host` every `interval` from a background thread and sets `flag`
/// on a notice.
pub fn watch_spot_notice(flag: &StopFlag, host: String, interval: Duration) {
    let flag = flag.clone();
    thread::spawn(move || {
        while !flag.requested() {
            if spot_notice(&host) == Some(true) {
                tracing::info!("Spot interruption notice; finishing the games in flight");
                flag.request();
                return;
            }
            thread::sleep(interval);
        }
    });
}
