//! How many tokens of each type an observation row holds, for the token
//! histograms `mtg-bot bench-env` reports and for the token budget tests.

use std::collections::BTreeMap;

use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::vocab::{TokenType, Vocabulary};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TokenCensus {
    counts: BTreeMap<TokenType, usize>,
}

impl TokenCensus {
    pub fn of(row: &ObsRow) -> Self {
        let mut counts = BTreeMap::new();
        for token in row.tokens() {
            let token_type = u8::try_from(token.token_type())
                .ok()
                .and_then(|code| TokenType::from_code(code).ok())
                .expect("ObsRow only holds tokens the encoder typed");
            *counts.entry(token_type).or_default() += 1;
        }
        Self { counts }
    }

    pub fn count(&self, token_type: TokenType) -> usize {
        self.counts.get(&token_type).copied().unwrap_or_default()
    }

    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }
}
