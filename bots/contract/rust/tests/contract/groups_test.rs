//! Identical battlefield tokens share one group token.

use mtg_bots_contract::constants::{cat_slot, num_slot};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{OwnList, RevealedCards};
use mtg_bots_contract::tensors::{ObsRow, Token};
use mtg_bots_contract::view::{
    Candidate, CandidateValues, Combat, DecisionPoint, Handle, ObjectView, Place, Ref,
};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, RelativeSeat, Seat, TokenType, Vocabulary};

use crate::views::{encoded, object, untapped, view, yes_no};

const GOBLIN_TOKEN: CardId = CardId(469);
const BEAR: CardId = CardId(480);

fn goblin(handle: u32, place: Place) -> ObjectView {
    ObjectView {
        is_token: true,
        ..object(handle, GOBLIN_TOKEN, Seat::Play, place)
    }
}

fn tapped() -> Place {
    Place::Battlefield {
        tapped: true,
        summoning_sick: false,
        face_down: false,
        creature: None,
        attached_to: None,
        combat: None,
    }
}

fn row(objects: Vec<ObjectView>, point: DecisionPoint) -> ObsRow {
    encoded(
        &view(objects, OwnList::default(), RevealedCards::default()),
        point,
    )
}

fn of_type(row: &ObsRow, kind: TokenType) -> Vec<Token> {
    row.tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::TOKEN_TYPE] == i32::from(kind.code()))
        .copied()
        .collect()
}

fn count(token: &Token) -> f32 {
    token.num[num_slot::COUNT] * num_slot::SCALES[num_slot::COUNT]
}

#[test]
fn identical_untapped_tokens_are_one_group() {
    let row = row(
        (1..=5).map(|handle| goblin(handle, untapped())).collect(),
        yes_no(),
    );
    assert!(of_type(&row, TokenType::Object).is_empty());
    let groups = of_type(&row, TokenType::Group);
    assert_eq!(groups.len(), 1);
    assert_eq!(count(&groups[0]), 5.0);
    assert_eq!(
        groups[0].cat[cat_slot::CONTROLLER],
        i32::from(RelativeSeat::Myself.code())
    );
    assert_eq!(groups[0].num[num_slot::IS_TOKEN], 1.0);
}

#[test]
fn tapped_and_untapped_tokens_are_separate_groups_in_a_fixed_order() {
    let mixed = vec![
        goblin(1, tapped()),
        goblin(2, untapped()),
        goblin(3, untapped()),
    ];
    let mut reversed = mixed.clone();
    reversed.reverse();
    let first = row(mixed, yes_no());
    assert_eq!(first, row(reversed, yes_no()));
    let counts: Vec<(f32, f32)> = of_type(&first, TokenType::Group)
        .iter()
        .map(|token| (token.num[num_slot::TAPPED], count(token)))
        .collect();
    assert_eq!(counts, [(0.0, 2.0), (1.0, 1.0)]);
}

#[test]
fn a_referenced_attacking_or_nontoken_permanent_stays_an_object() {
    let attacking = Place::Battlefield {
        tapped: true,
        summoning_sick: false,
        face_down: false,
        creature: None,
        attached_to: None,
        combat: Some(Combat::Attacking(Ref::Player(Seat::Draw))),
    };
    let objects = vec![
        goblin(1, untapped()),
        goblin(2, untapped()),
        goblin(3, attacking),
        object(4, BEAR, Seat::Play, untapped()),
        object(5, BEAR, Seat::Play, untapped()),
    ];
    let target = DecisionPoint {
        kind: DecisionKind::Target,
        candidates: vec![Candidate {
            kind: CandKind::TargetObject,
            card: None,
            refs: [Some(Ref::Object(Handle(1))), None],
            values: CandidateValues::default(),
        }],
    };
    let row = row(objects, target);
    assert_eq!(of_type(&row, TokenType::Object).len(), 4);
    let groups = of_type(&row, TokenType::Group);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        count(&groups[0]),
        1.0,
        "only the second untapped Goblin groups"
    );
}
