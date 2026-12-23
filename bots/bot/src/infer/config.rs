//! The service settings, and the rule that the service listens on a private
//! address only.

use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::time::Duration;

use mtg_bots_contract::constants::MAX_TOKENS;
use thiserror::Error;

/// The settings the spec fixes for Experiment 1.
pub mod defaults {
    use std::time::Duration;

    pub const PORT: u16 = 50051;
    pub const MAX_BATCH_ROWS: usize = 1024;
    /// Without a GPU memory budget, a model run is limited by rows only.
    pub const MAX_ROW_TOKENS: usize = MAX_BATCH_ROWS * super::MAX_TOKENS;
    pub const MAX_BATCH_WAIT: Duration = Duration::from_millis(2);
    /// A PPO step's actors ask for the latest checkpoint, the older ones their
    /// games started on, past-pool opponents and the two a ladder plays. With 4
    /// sessions that demand missed on almost every request, and each miss waits
    /// for a load and its parity check.
    pub const RESIDENT_SESSIONS: usize = 8;
    pub const POLL_INTERVAL: Duration = Duration::from_secs(10);
    pub const METRICS_INTERVAL: Duration = Duration::from_secs(60);
    /// A request of 1,024 rows at 256 tokens is about 130 MiB. Actors send
    /// one game step per row, and a typical row has under 100 tokens.
    pub const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;
    pub const CUDA_DEVICE: i32 = 0;
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error(
        "{0} is not a private address; the service listens only on a loopback, \
         RFC 1918 IPv4 or IPv6 unique local address"
    )]
    PublicBind(SocketAddr),
}

/// A socket address on a loopback, RFC 1918 IPv4 or IPv6 unique local
/// address. The unspecified addresses `0.0.0.0` and `::` are rejected, since
/// they listen on every interface, the public one included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivateAddr(SocketAddr);

impl PrivateAddr {
    pub fn new(addr: SocketAddr) -> Result<Self, ConfigError> {
        let private = match addr.ip() {
            IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
            IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local(),
        };
        if private {
            Ok(Self(addr))
        } else {
            Err(ConfigError::PublicBind(addr))
        }
    }

    pub fn get(self) -> SocketAddr {
        self.0
    }
}

/// Where the network runs. `Cuda` registers the CUDA execution provider and
/// fails the load when an operator cannot run there, instead of moving it to
/// the CPU. `arena_bytes` limits the memory arena of each session; without
/// it, an arena grows to the largest batch it has run and keeps that memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Device {
    Cpu,
    Cuda {
        device_id: i32,
        arena_bytes: Option<NonZeroUsize>,
    },
}

/// A batch closes when it holds `max_rows` rows or when its first request has
/// waited `max_wait`. A single request larger than `max_rows` runs alone.
/// The network runs a batch in groups of rows whose padded row-tokens, rows
/// times the widest token count, are at most `max_row_tokens`. Only this
/// limit bounds the memory of one model run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchLimits {
    pub max_rows: NonZeroUsize,
    pub max_wait: Duration,
    pub max_row_tokens: NonZeroUsize,
}

impl Default for BatchLimits {
    fn default() -> Self {
        Self {
            max_rows: NonZeroUsize::new(defaults::MAX_BATCH_ROWS)
                .expect("MAX_BATCH_ROWS is not zero"),
            max_wait: defaults::MAX_BATCH_WAIT,
            max_row_tokens: NonZeroUsize::new(defaults::MAX_ROW_TOKENS)
                .expect("MAX_ROW_TOKENS is not zero"),
        }
    }
}

/// Whether a checkpoint without a parity file may serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParityPolicy {
    Required,
    IfPresent,
}

#[derive(Debug, Clone)]
pub struct InferConfig {
    pub bind: PrivateAddr,
    /// The directory holding `latest.json` and one directory per checkpoint.
    pub checkpoints: PathBuf,
    pub device: Device,
    pub batch: BatchLimits,
    /// The latest checkpoint plus past ones an actor asked for.
    pub resident_sessions: NonZeroUsize,
    pub poll_interval: Duration,
    pub metrics_interval: Duration,
    pub parity: ParityPolicy,
    pub max_message_bytes: usize,
}
