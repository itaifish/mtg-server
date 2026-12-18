//! Encoded observation rows, as the encoder writes them and the network reads
//! them. `encoder.md` defines every slot.

use crate::constants::{cat_slot, CAND_NUM, F_CAT, F_NUM, MAX_TOKENS, NO_REF};
use crate::error::ContractError;
use crate::ids::DeckId;
use crate::vocab::{CandKind, TokenType, Vocabulary};

/// A position in an observation row's token list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TokenIndex(pub u16);

impl TokenIndex {
    pub const GLOBAL: Self = Self(0);

    pub fn code(index: Option<Self>) -> i32 {
        index.map_or(NO_REF, |index| i32::from(index.0))
    }

    pub fn from_code(code: i32) -> Result<Option<Self>, ContractError> {
        if code == NO_REF {
            return Ok(None);
        }
        u16::try_from(code)
            .map(|index| Some(Self(index)))
            .map_err(|_| ContractError::BadTokenRef { code })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Token {
    pub cat: [i32; F_CAT],
    pub num: [f32; F_NUM],
}

impl Token {
    pub fn token_type(&self) -> i32 {
        self.cat[cat_slot::TOKEN_TYPE]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EncodedCandidate {
    pub kind: CandKind,
    pub refs: [Option<TokenIndex>; 2],
    pub num: [f32; CAND_NUM],
}

/// One encoded observation: the acting seat's deck, its tokens with the
/// global token first, and the exact legal candidates. The list lengths are
/// the masks.
#[derive(Debug, Clone, PartialEq)]
pub struct ObsRow {
    deck: DeckId,
    tokens: Vec<Token>,
    candidates: Vec<EncodedCandidate>,
}

impl ObsRow {
    pub fn new(
        deck: DeckId,
        tokens: Vec<Token>,
        candidates: Vec<EncodedCandidate>,
    ) -> Result<Self, ContractError> {
        if tokens.is_empty() || tokens.len() > MAX_TOKENS {
            return Err(ContractError::TokenCount {
                tokens: tokens.len(),
            });
        }
        if tokens[0].token_type() != i32::from(TokenType::Global.code()) {
            return Err(ContractError::GlobalTokenFirst);
        }
        if candidates.is_empty() {
            return Err(ContractError::NoCandidates);
        }
        let dangling = candidates
            .iter()
            .flat_map(|candidate| candidate.refs)
            .flatten()
            .find(|index| usize::from(index.0) >= tokens.len());
        if let Some(index) = dangling {
            return Err(ContractError::DanglingRef {
                index: index.0,
                tokens: tokens.len(),
            });
        }
        Ok(Self {
            deck,
            tokens,
            candidates,
        })
    }

    pub fn deck(&self) -> DeckId {
        self.deck
    }

    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    pub fn candidates(&self) -> &[EncodedCandidate] {
        &self.candidates
    }
}
