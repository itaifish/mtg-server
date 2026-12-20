use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::view::{
    Candidate, CandidateValues, Counters, Handle, ObjectView, Place, PublicView, Ref,
};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat};
use mtg_bots_contract::MAX_TOKENS;
use mtg_encode::synthetic::SeatCell;
use mtg_encode::{EncodeError, EncodedDecision, ObservationEncoder, ReferenceEncoder};

use crate::support::generator;

const SEED: u64 = 11;
const FIRST_EXTRA_HANDLE: u32 = 100_000;
/// Below `CARD_CAPACITY` by more than `MAX_TOKENS`, so every id has an
/// embedding row.
const FIRST_DISTINCT_CARD: u32 = 2;

#[test]
fn the_reference_encoder_canonicalizes_then_matches_the_contract_encoder() {
    let sample = generator().sample(SEED);
    let mut point = sample.point.clone();
    let row = ReferenceEncoder
        .encode(&sample.view, &mut point)
        .expect("encodes");
    let mut expected_point = sample.point.clone();
    canonicalize(&sample.view, &mut expected_point).expect("canonicalizes");
    assert_eq!(
        point, expected_point,
        "the point is left in canonical order"
    );
    assert_eq!(row, encode(&sample.view, &expected_point).expect("encodes"));
}

#[test]
fn an_encoded_decision_takes_its_turn_and_kind_from_the_view_and_point() {
    let sample = generator().sample(SEED);
    let mut point = sample.point.clone();
    let decision =
        EncodedDecision::new(&ReferenceEncoder, &sample.view, &mut point, 9).expect("encodes");
    assert_eq!(decision.turn(), sample.view.turn);
    assert_eq!(decision.kind(), sample.point.kind);
    assert_eq!(decision.game_step(), 9);
}

fn command_objects(sample_view: &PublicView, count: u32) -> Vec<ObjectView> {
    (0..count)
        .map(|offset| ObjectView {
            handle: Handle(FIRST_EXTRA_HANDLE + offset),
            card: sample_view.objects[0].card,
            controller: Seat::Play,
            owner: Seat::Play,
            is_token: true,
            is_land: false,
            transformed: false,
            counters: Counters::default(),
            chosen_color: None,
            has_linked_effect: false,
            place: Place::Command,
        })
        .collect()
}

#[test]
fn a_view_over_the_token_budget_drops_unreferenced_tokens() {
    let sample = generator().sample(SEED);
    let mut view = sample.view.clone();
    let extra = u32::try_from(MAX_TOKENS).expect("small");
    view.objects.extend(command_objects(&sample.view, extra));
    let mut point = sample.point.clone();
    let row = ReferenceEncoder
        .encode(&view, &mut point)
        .expect("the overflow policy fits the view");
    assert_eq!(row.tokens().len(), MAX_TOKENS);
    assert!(row.dropped_tokens() > 0);
}

#[test]
fn referenced_objects_past_the_budget_are_an_overflow() {
    let sample = generator().sample_with(SEED, SeatCell::ALL[0], DecisionKind::ChooseObjects);
    let mut view = sample.view.clone();
    let extra = u32::try_from(MAX_TOKENS).expect("small");
    // Identical referenced objects fold into one group token, so each
    // object names a different card.
    let objects: Vec<ObjectView> = command_objects(&sample.view, extra)
        .into_iter()
        .zip(FIRST_DISTINCT_CARD..)
        .map(|(object, card)| ObjectView {
            card: CardId(card),
            ..object
        })
        .collect();
    let mut point = sample.point.clone();
    point.candidates = objects
        .iter()
        .map(|object| Candidate {
            kind: CandKind::ChooseObject,
            card: None,
            refs: [Some(Ref::Object(object.handle)), None],
            values: CandidateValues::default(),
        })
        .collect();
    view.objects.extend(objects);
    let error = ReferenceEncoder
        .encode(&view, &mut point)
        .expect_err("the referenced objects cannot drop");
    assert!(matches!(error, EncodeError::TokenOverflow { tokens } if tokens > MAX_TOKENS));
    assert!(error.is_overflow());
}

#[test]
fn a_point_with_no_candidates_is_not_an_overflow() {
    let sample = generator().sample_with(SEED, SeatCell::ALL[0], DecisionKind::YesNo);
    let mut point = sample.point.clone();
    point.candidates.clear();
    let error = ReferenceEncoder
        .encode(&sample.view, &mut point)
        .expect_err("no candidates");
    assert!(matches!(error, EncodeError::NoCandidates));
    assert!(!error.is_overflow());
}
