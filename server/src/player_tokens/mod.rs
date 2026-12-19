use std::collections::BTreeMap;

use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};

use mtg_engine::game::card::PlayerId;

/// 256 bits from the operating system, too many to guess.
const TOKEN_BYTES: usize = 32;

/// The secret token of each player in one game.
///
/// A player id is public, because every player sees it in the game state. The
/// token is what proves that a request comes from that player.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlayerTokens(BTreeMap<PlayerId, String>);

impl PlayerTokens {
    /// Creates a new token for the player, replacing any earlier one.
    pub fn issue(&mut self, player_id: &str) -> String {
        let mut bytes = [0u8; TOKEN_BYTES];
        OsRng.fill_bytes(&mut bytes);
        let token: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
        self.0.insert(player_id.to_string(), token.clone());
        token
    }

    pub fn revoke(&mut self, player_id: &str) {
        self.0.remove(player_id);
    }

    /// The player who holds `token`.
    pub fn player_for(&self, token: &str) -> Option<&PlayerId> {
        // No early return: the time taken must not show which player matched.
        self.0
            .iter()
            .fold(None, |holder, (player_id, player_token)| {
                if constant_time_eq(player_token.as_bytes(), token.as_bytes()) {
                    Some(player_id)
                } else {
                    holder
                }
            })
    }
}

/// Reads every byte, so that the time taken does not show how many leading
/// bytes of a guessed token are right.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests;
