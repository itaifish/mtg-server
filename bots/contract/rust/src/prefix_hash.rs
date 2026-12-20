//! The CSV text of a table with a memo of its prefix hashes. An inference
//! request from an older client names a prefix of a table, and the service
//! checks that stamp on every request, so each prefix is hashed once.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::ids::{sha256_hex, LINE_END};

pub struct PrefixHashes {
    text: String,
    memo: Mutex<HashMap<usize, String>>,
}

impl PrefixHashes {
    /// The text of a whole table whose `rows` rows hash to `sha256`, as its
    /// lock file says.
    pub fn new(text: &str, rows: usize, sha256: &str) -> Self {
        Self {
            text: text.to_owned(),
            memo: Mutex::new(HashMap::from([(rows, sha256.to_owned())])),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The SHA-256 of the header line and the first `rows` rows, byte for
    /// byte.
    pub fn sha256(&self, rows: usize) -> String {
        let mut memo = self.memo.lock().unwrap_or_else(PoisonError::into_inner);
        memo.entry(rows)
            .or_insert_with(|| prefix_sha256(&self.text, rows))
            .clone()
    }

    /// The number of prefixes hashed so far.
    pub fn memoized(&self) -> usize {
        self.memo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }
}

impl Clone for PrefixHashes {
    fn clone(&self) -> Self {
        let memo = self
            .memo
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        Self {
            text: self.text.clone(),
            memo: Mutex::new(memo),
        }
    }
}

impl fmt::Debug for PrefixHashes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrefixHashes")
            .field("bytes", &self.text.len())
            .field("memoized", &self.memoized())
            .finish()
    }
}

fn prefix_sha256(text: &str, rows: usize) -> String {
    let end = text
        .match_indices(LINE_END)
        .nth(rows)
        .map_or(text.len(), |(index, _)| index + 1);
    sha256_hex(&text.as_bytes()[..end])
}
