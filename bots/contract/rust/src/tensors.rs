//! Encoded observation rows, as the encoder writes them and the network reads
//! them. `encoder.md` defines every slot.

use std::cmp::Ordering;

use crate::constants::{
    cat_slot, CAND_NUM, CAND_REFS, F_CAT, F_NUM, MAX_CANDIDATES, MAX_TOKENS, NO_REF,
};
use crate::error::ContractError;
use crate::ids::{CardId, DeckId};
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

    fn links(&self) -> [i32; 2] {
        [self.cat[cat_slot::LINK], self.cat[cat_slot::LINK_SECOND]]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EncodedCandidate {
    pub kind: CandKind,
    /// The card table row a `name_card` or `creature_type` candidate names.
    pub card: Option<CardId>,
    pub refs: [Option<TokenIndex>; CAND_REFS],
    pub num: [f32; CAND_NUM],
}

impl EncodedCandidate {
    pub fn card_code(&self) -> i32 {
        self.card
            .map_or(0, |card| i32::try_from(card.0).unwrap_or(i32::MAX))
    }

    /// The canonical candidate order: by kind, named card, references with
    /// "none" first, then numbers. Every key is public data, so the order
    /// cannot show how the engine stores anything hidden.
    pub fn canonical_cmp(&self, other: &Self) -> Ordering {
        self.kind
            .code()
            .cmp(&other.kind.code())
            .then(self.card_code().cmp(&other.card_code()))
            .then_with(|| {
                self.refs
                    .map(TokenIndex::code)
                    .cmp(&other.refs.map(TokenIndex::code))
            })
            .then_with(|| {
                self.num
                    .iter()
                    .zip(&other.num)
                    .map(|(left, right)| left.total_cmp(right))
                    .find(|order| order.is_ne())
                    .unwrap_or(Ordering::Equal)
            })
    }
}

/// One encoded observation: the acting seat's deck, its tokens with the
/// global token first, and the exact legal candidates in canonical order.
/// The list lengths are the masks.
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
        if candidates.is_empty() || candidates.len() > MAX_CANDIDATES {
            return Err(ContractError::CandidateCount {
                candidates: candidates.len(),
            });
        }
        let token_count = tokens.len();
        let in_range = |code: i32| {
            code == NO_REF || usize::try_from(code).is_ok_and(|index| index < token_count)
        };
        if let Some(code) = tokens
            .iter()
            .flat_map(Token::links)
            .find(|code| !in_range(*code))
        {
            return Err(ContractError::BadTokenRef { code });
        }
        let dangling = candidates
            .iter()
            .flat_map(|candidate| candidate.refs)
            .flatten()
            .find(|index| usize::from(index.0) >= token_count);
        if let Some(index) = dangling {
            return Err(ContractError::DanglingRef {
                index: index.0,
                tokens: token_count,
            });
        }
        if let Some(position) = candidates
            .windows(2)
            .position(|pair| pair[0].canonical_cmp(&pair[1]).is_ge())
        {
            return Err(ContractError::NotCanonical {
                position: position + 1,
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
