use std::iter::repeat_n;

use mtg_bots_contract::constants::{
    cat_slot, CAND_NUM, F_CAT, F_NUM, MAX_CANDIDATES, MAX_TOKENS, NO_REF,
};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::tensors::{EncodedCandidate, ObsRow, Token, TokenIndex};
use mtg_bots_contract::vocab::{CandKind, TokenType, Vocabulary};

fn token(token_type: TokenType) -> Token {
    let mut cat = [0; F_CAT];
    cat[cat_slot::TOKEN_TYPE] = i32::from(token_type.code());
    cat[cat_slot::LINK] = NO_REF;
    cat[cat_slot::LINK_SECOND] = NO_REF;
    Token {
        cat,
        num: [0.0; F_NUM],
    }
}

fn candidate(kind: CandKind, refs: [Option<TokenIndex>; 2]) -> EncodedCandidate {
    EncodedCandidate {
        kind,
        card: None,
        refs,
        num: [0.0; CAND_NUM],
    }
}

fn pass() -> EncodedCandidate {
    candidate(CandKind::PassPriority, [None, None])
}

#[test]
fn a_valid_row_builds() {
    let row = ObsRow::new(
        DeckId(3),
        vec![token(TokenType::Global), token(TokenType::Player)],
        vec![candidate(CandKind::CastSpell, [Some(TokenIndex(1)), None])],
    )
    .expect("valid");
    assert_eq!(row.deck(), DeckId(3));
    assert_eq!(row.tokens().len(), 2);
}

#[test]
fn the_global_token_comes_first() {
    let error =
        ObsRow::new(DeckId(0), vec![token(TokenType::Player)], vec![pass()]).expect_err("invalid");
    assert!(matches!(error, ContractError::GlobalTokenFirst));
}

#[test]
fn token_and_candidate_counts_are_bounded() {
    let error = ObsRow::new(DeckId(0), vec![], vec![pass()]).expect_err("invalid");
    assert!(matches!(error, ContractError::TokenCount { tokens: 0 }));
    let mut tokens = vec![token(TokenType::Global)];
    tokens.extend(repeat_n(token(TokenType::Object), MAX_TOKENS));
    assert!(matches!(
        ObsRow::new(DeckId(0), tokens, vec![pass()]),
        Err(ContractError::TokenCount { .. })
    ));
    assert!(matches!(
        ObsRow::new(DeckId(0), vec![token(TokenType::Global)], vec![]),
        Err(ContractError::CandidateCount { candidates: 0 })
    ));
    let many: Vec<EncodedCandidate> = (0..=MAX_CANDIDATES)
        .map(|index| EncodedCandidate {
            kind: CandKind::Number,
            card: None,
            refs: [None, None],
            num: [index as f32; CAND_NUM],
        })
        .collect();
    assert!(matches!(
        ObsRow::new(DeckId(0), vec![token(TokenType::Global)], many),
        Err(ContractError::CandidateCount { .. })
    ));
}

#[test]
fn references_must_point_at_tokens() {
    let error = ObsRow::new(
        DeckId(0),
        vec![token(TokenType::Global)],
        vec![candidate(CandKind::CastSpell, [None, Some(TokenIndex(1))])],
    )
    .expect_err("invalid");
    assert!(matches!(
        error,
        ContractError::DanglingRef {
            index: 1,
            tokens: 1
        }
    ));
    let mut linked = token(TokenType::Global);
    linked.cat[cat_slot::LINK] = 4;
    assert!(matches!(
        ObsRow::new(DeckId(0), vec![linked], vec![pass()]),
        Err(ContractError::BadTokenRef { code: 4 })
    ));
}

#[test]
fn candidates_must_be_in_canonical_order_without_duplicates() {
    let tokens = || vec![token(TokenType::Global)];
    let order = ObsRow::new(
        DeckId(0),
        tokens(),
        vec![candidate(CandKind::CastSpell, [None, None]), pass()],
    );
    assert!(matches!(
        order,
        Err(ContractError::NotCanonical { position: 1 })
    ));
    assert!(matches!(
        ObsRow::new(DeckId(0), tokens(), vec![pass(), pass()]),
        Err(ContractError::NotCanonical { position: 1 })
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
