//! Seeds and draws derived by hashing, so an actor's schedule and an
//! evaluation's games depend only on their names and counters.

use mtg_bots_contract::episode::EpisodeId;
use mtg_bots_contract::EPISODE_ID_BYTES;
use sha2::{Digest, Sha256};

/// The hash input prefixes, one per use, so two uses never share a draw.
pub mod domain {
    pub const GAME_SEED: &[u8] = b"mtg-bot-game-seed-v1";
    pub const SEAT_CELL: &[u8] = b"mtg-bot-seat-cell-v1";
    pub const OPPONENT: &[u8] = b"mtg-bot-opponent-v1";
    pub const EPISODE_ID: &[u8] = b"mtg-bot-episode-id-v1";
    pub const EVAL_SEED: &[u8] = b"mtg-bot-eval-seed-v1";
    pub const SCENARIO: &[u8] = b"mtg-bot-scenario-v1";
    pub const RECIPE_DEAL: &[u8] = b"mtg-bot-recipe-deal-v1";
}

const WORD_BYTES: usize = 8;
const UNIFORM_BITS: u32 = 53;

/// UUIDv7 layout (RFC 9562 section 5.7): 48 bits of Unix milliseconds,
/// the version nibble 7, then the variant bits 10.
mod uuid_v7 {
    pub const TIMESTAMP_BYTES: usize = 6;
    pub const VERSION_BYTE: usize = 6;
    pub const VERSION: u8 = 0x70;
    pub const VARIANT_BYTE: usize = 8;
    pub const VARIANT: u8 = 0x80;
    pub const LOW_NIBBLE: u8 = 0x0f;
    pub const LOW_SIX_BITS: u8 = 0x3f;
    pub const TIMESTAMP_BITS: u32 = 48;
}

/// SHA-256 over the domain and each part, every part prefixed by its
/// length so `("ab", "c")` and `("a", "bc")` differ.
pub fn digest(domain: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(domain);
    for part in parts {
        hasher.update((part.len() as u64).to_le_bytes());
        hasher.update(part);
    }
    hasher.finalize().into()
}

/// The first eight bytes of the digest, big-endian.
pub fn word(domain: &[u8], parts: &[&[u8]]) -> u64 {
    let bytes: [u8; WORD_BYTES] = digest(domain, parts)[..WORD_BYTES]
        .try_into()
        .expect("a SHA-256 digest has 32 bytes");
    u64::from_be_bytes(bytes)
}

/// A draw in [0, 1) from the top 53 bits of `word`.
pub fn uniform(domain: &[u8], parts: &[&[u8]]) -> f64 {
    let bits = word(domain, parts) >> (u64::BITS - UNIFORM_BITS);
    bits as f64 / (1u64 << UNIFORM_BITS) as f64
}

/// A draw in `0..count`. `count` must not be zero.
pub fn index(domain: &[u8], parts: &[&[u8]], count: usize) -> usize {
    let draw = uniform(domain, parts) * count as f64;
    (draw as usize).min(count - 1)
}

/// A UUIDv7 whose random bits come from `parts`, so a replayed game gets
/// the same id when the clock reads the same millisecond.
pub fn episode_id(unix_ms: u64, parts: &[&[u8]]) -> EpisodeId {
    let random = digest(domain::EPISODE_ID, parts);
    let mut bytes = [0u8; EPISODE_ID_BYTES];
    let timestamp = (unix_ms & ((1u64 << uuid_v7::TIMESTAMP_BITS) - 1)).to_be_bytes();
    bytes[..uuid_v7::TIMESTAMP_BYTES]
        .copy_from_slice(&timestamp[WORD_BYTES - uuid_v7::TIMESTAMP_BYTES..]);
    bytes[uuid_v7::TIMESTAMP_BYTES..]
        .copy_from_slice(&random[..EPISODE_ID_BYTES - uuid_v7::TIMESTAMP_BYTES]);
    bytes[uuid_v7::VERSION_BYTE] =
        uuid_v7::VERSION | (bytes[uuid_v7::VERSION_BYTE] & uuid_v7::LOW_NIBBLE);
    bytes[uuid_v7::VARIANT_BYTE] =
        uuid_v7::VARIANT | (bytes[uuid_v7::VARIANT_BYTE] & uuid_v7::LOW_SIX_BITS);
    EpisodeId(bytes)
}
