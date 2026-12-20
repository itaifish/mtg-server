//! The labels of an episode that no model input may read: the hashes of both
//! seats' lists and the preset rows they match. They are a separate type from
//! `ObsRow`, and `collate::collate` takes observation rows only, so a label
//! cannot reach the ONNX inputs:
//!
//! ```compile_fail,E0308
//! use mtg_bots_contract::collate::collate;
//! use mtg_bots_contract::labels::{ListHash, PrivilegedLabels};
//!
//! let hash = ListHash([0; 32]);
//! let labels = PrivilegedLabels {
//!     list_sha256: hash,
//!     opponent_list_sha256: hash,
//!     preset: None,
//!     opponent_preset: None,
//! };
//! collate(&[labels]);
//! ```

use crate::constants::LIST_SHA256_BYTES;
use crate::error::ContractError;
use crate::ids::{hex, DeckId};

const HEX_DIGITS_PER_BYTE: usize = 2;
const HEX_RADIX: u32 = 16;

/// The SHA-256 of a decklist, as `ids::decklist_sha256` computes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ListHash(pub [u8; LIST_SHA256_BYTES]);

impl ListHash {
    pub fn from_hex(text: &str) -> Result<Self, ContractError> {
        let bad = || ContractError::BadListHash {
            hash: text.to_owned(),
        };
        if text.len() != LIST_SHA256_BYTES * HEX_DIGITS_PER_BYTE || !text.is_ascii() {
            return Err(bad());
        }
        let bytes: Vec<u8> = (0..text.len())
            .step_by(HEX_DIGITS_PER_BYTE)
            .map(|start| u8::from_str_radix(&text[start..start + HEX_DIGITS_PER_BYTE], HEX_RADIX))
            .collect::<Result<_, _>>()
            .map_err(|_| bad())?;
        Ok(Self(bytes.try_into().map_err(|_| bad())?))
    }

    pub fn to_hex(&self) -> String {
        hex(&self.0)
    }
}

/// Who played what in one episode. Evaluation, the Bradley-Terry deck terms
/// and the training-only critic read these, and the observation never does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivilegedLabels {
    pub list_sha256: ListHash,
    pub opponent_list_sha256: ListHash,
    /// The `deck_ids.csv` row the seat's list equals, if any.
    pub preset: Option<DeckId>,
    pub opponent_preset: Option<DeckId>,
}
