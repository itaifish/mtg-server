//! A view too large for `MAX_TOKENS` encodes by the overflow policy: storm
//! copies and revealed library cards group, unreferenced tokens drop in a
//! fixed order, nothing a candidate names is ever dropped, and identical
//! referenced objects fold into a group only when nothing else fits.

use mtg_bots_contract::constants::{cat_slot, num_slot, LIST_MAX_TOKENS, MAX_TOKENS};
use mtg_bots_contract::encode::{canonicalize, encode, encode_candidates};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::RevealedCards;
use mtg_bots_contract::tensors::{ObsRow, Token};
use mtg_bots_contract::view::{
    Candidate, CandidateValues, DecisionPoint, Handle, ObjectView, Place, PublicView, Ref,
};
use mtg_bots_contract::vocab::{
    CandKind, DecisionKind, Seat, StackKind, TokenType, Vocabulary, Zone,
};

use crate::views::{encoded, object, untapped, view, yes_no};

const GRAPESHOT: CardId = CardId(40);
const COUNTERSPELL: CardId = CardId(41);
const FETCHED: CardId = CardId(42);
const FIRST_GRAVE_CARD: u32 = 100;
const FIRST_LAND_CARD: u32 = 1000;
/// Storm 6 puts 6 copies above the original Grapeshot.
const STORM_COPIES: u32 = 6;

fn on_stack(handle: u32, card: CardId, position: u16, target: Option<Ref>) -> ObjectView {
    object(
        handle,
        card,
        Seat::Draw,
        Place::Stack {
            kind: StackKind::Spell,
            position,
            first_target: target,
        },
    )
}

fn storm_stack() -> Vec<ObjectView> {
    (0..=STORM_COPIES)
        .map(|position| {
            on_stack(
                position + 1,
                GRAPESHOT,
                u16::try_from(position).expect("small"),
                Some(Ref::Player(Seat::Play)),
            )
        })
        .collect()
}

fn tokens_of(row: &ObsRow, kind: TokenType) -> Vec<Token> {
    row.tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::TOKEN_TYPE] == i32::from(kind.code()))
        .copied()
        .collect()
}

fn dropped(row: &ObsRow) -> f32 {
    row.tokens()[0].num[num_slot::DROPPED_TOKENS] * num_slot::SCALES[num_slot::DROPPED_TOKENS]
}

fn count(token: &Token) -> f32 {
    token.num[num_slot::COUNT] * num_slot::SCALES[num_slot::COUNT]
}

fn pick(handle: u32) -> Candidate {
    Candidate {
        kind: CandKind::ChooseObject,
        card: None,
        refs: [Some(Ref::Object(Handle(handle))), None],
        values: CandidateValues::default(),
    }
}

fn choose(handles: impl IntoIterator<Item = u32>) -> DecisionPoint {
    DecisionPoint {
        kind: DecisionKind::ChooseObjects,
        candidates: handles.into_iter().map(pick).collect(),
    }
}

fn graveyard(count: u32, first_handle: u32) -> impl Iterator<Item = ObjectView> {
    (0..count).map(move |offset| {
        object(
            first_handle + offset,
            CardId(FIRST_GRAVE_CARD + offset),
            Seat::Draw,
            Place::Graveyard,
        )
    })
}

fn lands(count: u32, first_handle: u32) -> impl Iterator<Item = ObjectView> {
    (0..count).map(move |offset| {
        object(
            first_handle + offset,
            CardId(FIRST_LAND_CARD + offset),
            Seat::Play,
            untapped(),
        )
    })
}

fn encode_point(view: &PublicView, mut point: DecisionPoint) -> Result<ObsRow, ContractError> {
    canonicalize(view, &mut point)?;
    encode(view, &point)
}

#[test]
fn storm_copies_are_one_group_token_at_the_top_of_the_run() {
    let row = encoded(
        &view(storm_stack(), Default::default(), RevealedCards::default()),
        yes_no(),
    );
    let groups = tokens_of(&row, TokenType::Group);
    assert_eq!(groups.len(), 1);
    assert_eq!(
        count(&groups[0]),
        f32::from(u16::try_from(STORM_COPIES + 1).expect("small"))
    );
    assert_eq!(groups[0].cat[cat_slot::ZONE], i32::from(Zone::Stack.code()));
    assert_eq!(groups[0].num[num_slot::STACK_POSITION], 0.0);
    assert!(tokens_of(&row, TokenType::Object).is_empty());
    assert_eq!(dropped(&row), 0.0);
}

/// A counterspell's target stays an object token, and splits the run.
#[test]
fn a_referenced_copy_is_never_grouped() {
    let mut objects = storm_stack();
    objects.push(on_stack(
        50,
        COUNTERSPELL,
        u16::try_from(STORM_COPIES + 1).expect("small"),
        Some(Ref::Object(Handle(4))),
    ));
    let row = encoded(
        &view(objects, Default::default(), RevealedCards::default()),
        yes_no(),
    );
    let counts: Vec<f32> = tokens_of(&row, TokenType::Group)
        .iter()
        .map(count)
        .collect();
    assert_eq!(counts, [3.0, 3.0], "the copies above and below the target");
    assert_eq!(tokens_of(&row, TokenType::Object).len(), 2);
}

#[test]
fn identical_revealed_library_cards_group_unless_a_candidate_names_them() {
    let library = |handle| {
        object(
            handle,
            FETCHED,
            Seat::Play,
            Place::Library { position: None },
        )
    };
    let objects: Vec<ObjectView> = (1..=4).map(library).collect();
    let plain = encoded(
        &view(
            objects.clone(),
            Default::default(),
            RevealedCards::default(),
        ),
        yes_no(),
    );
    let groups = tokens_of(&plain, TokenType::Group);
    assert_eq!(groups.len(), 1);
    assert_eq!(count(&groups[0]), 4.0);
    let search = encode_point(
        &view(objects, Default::default(), RevealedCards::default()),
        choose([1, 2]),
    )
    .expect("encodes");
    assert_eq!(tokens_of(&search, TokenType::Object).len(), 2);
    assert_eq!(count(&tokens_of(&search, TokenType::Group)[0]), 2.0);
}

/// The graveyard drops before the battlefield, and the chosen graveyard card
/// stays because a candidate names it.
#[test]
fn unreferenced_tokens_drop_in_the_fixed_order_and_are_counted() {
    let room = MAX_TOKENS - 3;
    let lands_count = u32::try_from(room - 10).expect("small");
    let grave_count = 40;
    let first_grave = 10_000;
    let objects: Vec<ObjectView> = lands(lands_count, 1)
        .chain(graveyard(grave_count, first_grave))
        .collect();
    let chosen = first_grave + grave_count - 1;
    let row = encode_point(
        &view(objects, Default::default(), RevealedCards::default()),
        choose([chosen, 1]),
    )
    .expect("the overflow policy fits the view");
    assert_eq!(row.tokens().len(), MAX_TOKENS);
    let objects = tokens_of(&row, TokenType::Object);
    let graves = row
        .tokens()
        .iter()
        .filter(|token| token.cat[cat_slot::ZONE] == i32::from(Zone::Graveyard.code()))
        .count();
    assert_eq!(graves, 10, "30 graveyard cards dropped");
    assert_eq!(dropped(&row), 30.0);
    let chosen_card = i32::try_from(FIRST_GRAVE_CARD + grave_count - 1).expect("small");
    assert!(objects
        .iter()
        .any(|token| token.cat[cat_slot::CARD_ID] == chosen_card));
    assert_eq!(
        objects
            .iter()
            .filter(|token| token.cat[cat_slot::ZONE] == i32::from(Zone::Battlefield.code()))
            .count(),
        usize::try_from(lands_count).expect("small")
    );
}

#[test]
fn the_same_overflowing_view_always_drops_the_same_tokens() {
    let objects: Vec<ObjectView> = lands(300, 1).chain(graveyard(300, 5_000)).collect();
    let first = encoded(
        &view(
            objects.clone(),
            Default::default(),
            RevealedCards::default(),
        ),
        yes_no(),
    );
    let mut reversed = objects;
    reversed.reverse();
    let second = encoded(
        &view(reversed, Default::default(), RevealedCards::default()),
        yes_no(),
    );
    assert_eq!(first, second);
    assert_eq!(dropped(&first), 91.0);
}

#[test]
fn revealed_cards_past_their_segment_drop_and_are_counted() {
    let mut revealed = RevealedCards::default();
    let extra = 5;
    let cards = u32::try_from(LIST_MAX_TOKENS).expect("small") + extra;
    revealed.observe((0..cards).map(|offset| CardId(FIRST_GRAVE_CARD + offset)));
    let row = encoded(&view(vec![], Default::default(), revealed), yes_no());
    assert_eq!(tokens_of(&row, TokenType::Deck).len(), LIST_MAX_TOKENS);
    assert_eq!(
        dropped(&row),
        f32::from(u16::try_from(extra).expect("small"))
    );
}

#[test]
fn referenced_objects_that_cannot_fit_are_an_error() {
    let count = u32::try_from(MAX_TOKENS).expect("small");
    let objects: Vec<ObjectView> = graveyard(count, 1).collect();
    let result = encode_point(
        &view(objects, Default::default(), RevealedCards::default()),
        choose(1..=count),
    );
    assert!(matches!(result, Err(ContractError::StateTokenCount { .. })));
}

/// More identical referenced permanents than the observation holds fold
/// into one group token, so every candidate that names one of them encodes
/// the same. The environment keeps the first of those candidates, and the
/// point it shows then references one permanent and fits by the drop order.
#[test]
fn identical_referenced_objects_fold_so_their_candidates_merge() {
    let permanents = u32::try_from(MAX_TOKENS).expect("small");
    let objects: Vec<ObjectView> = (1..=permanents)
        .map(|handle| object(handle, FETCHED, Seat::Play, untapped()))
        .collect();
    let view = view(objects, Default::default(), RevealedCards::default());
    let encoded = encode_candidates(&view, &choose(1..=permanents)).expect("the candidates fold");
    assert!(encoded.windows(2).all(|pair| pair[0] == pair[1]));
    let row = encode_point(&view, choose([1])).expect("the merged point fits");
    assert_eq!(tokens_of(&row, TokenType::Object).len(), MAX_TOKENS - 3);
    assert_eq!(dropped(&row), 3.0);
}
