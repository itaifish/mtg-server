//! A byte form of an observation row that depends only on the encoding, not
//! on the Arrow or zstd version, so two runs can compare encodings byte for
//! byte and fixtures can pin them by hash.

use mtg_bots_contract::ids::sha256_hex;
use mtg_bots_contract::tensors::{ObsRow, TokenIndex};
use mtg_bots_contract::vocab::Vocabulary;

/// Little-endian throughout: the deck id, the token count, each token's
/// categorical then numeric slots (floats as IEEE bits), the candidate
/// count, then each candidate's kind code, card code, references and
/// numbers.
pub fn row_bytes(row: &ObsRow) -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend(row.deck().0.to_le_bytes());
    bytes.extend(length(row.tokens().len()));
    for token in row.tokens() {
        token
            .cat
            .iter()
            .for_each(|code| bytes.extend(code.to_le_bytes()));
        token
            .num
            .iter()
            .for_each(|value| bytes.extend(value.to_bits().to_le_bytes()));
    }
    bytes.extend(length(row.candidates().len()));
    for candidate in row.candidates() {
        bytes.push(candidate.kind.code());
        bytes.extend(candidate.card_code().to_le_bytes());
        candidate
            .refs
            .iter()
            .for_each(|reference| bytes.extend(TokenIndex::code(*reference).to_le_bytes()));
        candidate
            .num
            .iter()
            .for_each(|value| bytes.extend(value.to_bits().to_le_bytes()));
    }
    bytes
}

/// The hex SHA-256 of `row_bytes`.
pub fn row_sha256(row: &ObsRow) -> String {
    sha256_hex(&row_bytes(row))
}

fn length(count: usize) -> [u8; 4] {
    u32::try_from(count)
        .expect("ObsRow caps tokens and candidates far below u32::MAX")
        .to_le_bytes()
}
