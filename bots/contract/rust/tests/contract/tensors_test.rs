use std::iter::repeat_n;

use mtg_bots_contract::constants::{cat_slot, CAND_NUM, F_CAT, F_NUM, MAX_TOKENS, NO_REF};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use mtg_bots_contract::vocab::{CandKind, TokenType, Vocabulary};

fn token(token_type: TokenType) -> Token {
    let mut cat = [0; F_CAT];
    cat[cat_slot::TOKEN_TYPE] = i32::from(token_type.code());
    Token {
        cat,
        num: [0.0; F_NUM],
    }
}

fn candidate(refs: [Option<TokenIndex>; 2]) -> EncodedCandidate {
    EncodedCandidate {
        kind: CandKind::PassPriority,
        refs,
        num: [0.0; CAND_NUM],
    }
}

#[test]
fn a_valid_row_builds() {
    let row = ObsRow::new(
        DeckId(3),
        vec![token(TokenType::Global), token(TokenType::Player)],
        vec![candidate([Some(TokenIndex(1)), None])],
    )
    .expect("valid");
    assert_eq!(row.deck(), DeckId(3));
    assert_eq!(row.tokens().len(), 2);
}

#[test]
fn the_global_token_comes_first() {
    let error = ObsRow::new(
        DeckId(0),
        vec![token(TokenType::Player)],
        vec![candidate([None, None])],
    )
    .expect_err("invalid");
    assert!(matches!(error, ContractError::GlobalTokenFirst));
}

#[test]
fn token_counts_are_bounded() {
    let error = ObsRow::new(DeckId(0), vec![], vec![candidate([None, None])]).expect_err("invalid");
    assert!(matches!(error, ContractError::TokenCount { tokens: 0 }));
    let mut tokens = vec![token(TokenType::Global)];
    tokens.extend(repeat_n(token(TokenType::Object), MAX_TOKENS));
    let error = ObsRow::new(DeckId(0), tokens, vec![candidate([None, None])]).expect_err("invalid");
    assert!(matches!(error, ContractError::TokenCount { .. }));
}

#[test]
fn candidates_are_required_and_must_point_at_tokens() {
    let error =
        ObsRow::new(DeckId(0), vec![token(TokenType::Global)], vec![]).expect_err("invalid");
    assert!(matches!(error, ContractError::NoCandidates));
    let error = ObsRow::new(
        DeckId(0),
        vec![token(TokenType::Global)],
        vec![candidate([None, Some(TokenIndex(1))])],
    )
    .expect_err("invalid");
    assert!(matches!(
        error,
        ContractError::DanglingRef {
            index: 1,
            tokens: 1
        }
    ));
}

#[test]
fn token_refs_round_trip_through_their_codes() {
    assert_eq!(TokenIndex::code(None), NO_REF);
    assert_eq!(TokenIndex::from_code(NO_REF).expect("valid"), None);
    assert_eq!(
        TokenIndex::from_code(7).expect("valid"),
        Some(TokenIndex(7))
    );
    assert!(TokenIndex::from_code(-2).is_err());
}
