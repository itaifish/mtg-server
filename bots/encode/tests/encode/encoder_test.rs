use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::view::{Counters, Handle, ObjectView, Place};
use mtg_bots_contract::vocab::{DecisionKind, Seat};
use mtg_bots_contract::MAX_TOKENS;
use mtg_encode::synthetic::SeatCell;
use mtg_encode::{EncodeError, EncodedDecision, ObservationEncoder, ReferenceEncoder};

use crate::support::generator;

const SEED: u64 = 11;
const FIRST_EXTRA_HANDLE: u32 = 100_000;

#[test]
fn the_reference_encoder_canonicalizes_then_matches_the_contract_encoder() {
    let sample = generator().sample(SEED);
    let mut point = sample.point.clone();
    let row = ReferenceEncoder
        .encode(&sample.view, &mut point, sample.deck)
        .expect("encodes");
    let mut expected_point = sample.point.clone();
    canonicalize(&sample.view, &mut expected_point).expect("canonicalizes");
    assert_eq!(
        point, expected_point,
        "the point is left in canonical order"
    );
    assert_eq!(
        row,
        encode(&sample.view, &expected_point, sample.deck).expect("encodes")
    );
}

#[test]
fn an_encoded_decision_takes_its_turn_and_kind_from_the_view_and_point() {
    let sample = generator().sample(SEED);
    let mut point = sample.point.clone();
    let decision =
        EncodedDecision::new(&ReferenceEncoder, &sample.view, &mut point, sample.deck, 9)
            .expect("encodes");
    assert_eq!(decision.turn(), sample.view.turn);
    assert_eq!(decision.kind(), sample.point.kind);
    assert_eq!(decision.game_step(), 9);
    assert_eq!(decision.row().deck(), sample.deck);
}

#[test]
fn a_view_over_the_token_budget_is_an_overflow() {
    let sample = generator().sample(SEED);
    let mut view = sample.view.clone();
    let extra = u32::try_from(MAX_TOKENS).expect("small");
    view.objects.extend((0..extra).map(|offset| ObjectView {
        handle: Handle(FIRST_EXTRA_HANDLE + offset),
        card: sample.view.objects[0].card,
        controller: Seat::Play,
        owner: Seat::Play,
        is_token: true,
        is_land: false,
        counters: Counters::default(),
        chosen_color: None,
        has_linked_effect: false,
        place: Place::Command,
    }));
    let mut point = sample.point.clone();
    let error = ReferenceEncoder
        .encode(&view, &mut point, sample.deck)
        .expect_err("too many tokens");
    assert!(matches!(error, EncodeError::TokenOverflow { tokens } if tokens > MAX_TOKENS));
    assert!(error.is_overflow());
}

#[test]
fn a_point_with_no_candidates_is_not_an_overflow() {
    let sample = generator().sample_with(SEED, SeatCell::ALL[0], DecisionKind::YesNo);
    let mut point = sample.point.clone();
    point.candidates.clear();
    let error = ReferenceEncoder
        .encode(&sample.view, &mut point, sample.deck)
        .expect_err("no candidates");
    assert!(matches!(error, EncodeError::NoCandidates));
    assert!(!error.is_overflow());
}
