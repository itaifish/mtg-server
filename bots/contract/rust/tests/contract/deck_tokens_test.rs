//! The agent's list reaches the observation card by card, and nothing about
//! the opponent's list but what the agent has seen.

use mtg_bots_contract::constants::cat_slot;
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{DeckList, OwnList, RevealedCards};
use mtg_bots_contract::tensors::{ObsRow, Token};
use mtg_bots_contract::view::{ObjectView, Place};
use mtg_bots_contract::vocab::{Seat, Section, TokenType, Vocabulary};

use crate::views::{encoded, object, own_list, untapped, view, yes_no};

const BOLT: CardId = CardId(60);
const SHOCK: CardId = CardId(61);
const GOBLIN: CardId = CardId(62);
const MOUNTAIN: CardId = CardId(63);
const BLAST: CardId = CardId(64);
const OPPONENT_LAND: CardId = CardId(70);
const OPPONENT_SPELL: CardId = CardId(71);
const OPPONENT_HIDDEN_A: CardId = CardId(72);
const OPPONENT_HIDDEN_B: CardId = CardId(73);

fn list(main: &[(CardId, u16)], sideboard: &[(CardId, u16)]) -> DeckList {
    DeckList::new(main.iter().copied(), sideboard.iter().copied()).expect("a narrow list")
}

fn burn() -> DeckList {
    list(&[(BOLT, 4), (GOBLIN, 4), (MOUNTAIN, 52)], &[(BLAST, 2)])
}

/// The agent's battlefield Mountain and the opponent's revealed land.
fn board() -> Vec<ObjectView> {
    vec![
        object(1, MOUNTAIN, Seat::Play, untapped()),
        object(2, OPPONENT_LAND, Seat::Draw, untapped()),
    ]
}

fn tally(list: &DeckList, objects: &[ObjectView]) -> OwnList {
    let seen: Vec<(Section, CardId)> = objects
        .iter()
        .filter(|object| {
            object.owner == Seat::Play && !matches!(object.place, Place::Library { .. })
        })
        .map(|object| (Section::Main, object.card))
        .collect();
    own_list(list, &seen)
}

fn revealed(objects: &[ObjectView]) -> RevealedCards {
    let mut revealed = RevealedCards::default();
    revealed.observe(
        objects
            .iter()
            .filter(|object| object.owner == Seat::Draw)
            .map(|object| object.card),
    );
    revealed
}

fn row(list: &DeckList) -> ObsRow {
    let objects = board();
    encoded(
        &view(objects.clone(), tally(list, &objects), revealed(&objects)),
        yes_no(),
    )
}

fn deck_card(token: &Token) -> Option<i32> {
    (token.cat[cat_slot::TOKEN_TYPE] == i32::from(TokenType::Deck.code()))
        .then_some(token.cat[cat_slot::CARD_ID])
}

/// The tokens of `left` that `right` does not have, matched as a multiset.
fn only_in(left: &ObsRow, right: &ObsRow) -> Vec<Token> {
    let mut rest: Vec<Token> = right.tokens().to_vec();
    left.tokens()
        .iter()
        .filter(
            |token| match rest.iter().position(|other| other == *token) {
                Some(position) => {
                    rest.remove(position);
                    false
                }
                None => true,
            },
        )
        .copied()
        .collect()
}

#[test]
fn the_same_multiset_in_another_print_order_encodes_the_same() {
    let reordered = list(
        &[
            (MOUNTAIN, 40),
            (GOBLIN, 4),
            (MOUNTAIN, 12),
            (BOLT, 1),
            (BOLT, 3),
        ],
        &[(BLAST, 1), (BLAST, 1)],
    );
    assert_eq!(row(&reordered), row(&burn()));
}

#[test]
fn one_swapped_card_changes_only_that_cards_tokens() {
    let swapped = list(&[(SHOCK, 4), (GOBLIN, 4), (MOUNTAIN, 52)], &[(BLAST, 2)]);
    let before = row(&burn());
    let after = row(&swapped);
    let code = |card: CardId| Some(i32::try_from(card.0).expect("small"));
    let removed: Vec<Option<i32>> = only_in(&before, &after).iter().map(deck_card).collect();
    let added: Vec<Option<i32>> = only_in(&after, &before).iter().map(deck_card).collect();
    assert_eq!(removed, [code(BOLT)]);
    assert_eq!(added, [code(SHOCK)]);
    assert_eq!(before.candidates(), after.candidates());
    assert_eq!(before.tokens().len(), after.tokens().len());
}

#[test]
fn shuffling_the_library_leaves_the_deck_tokens_alone() {
    let library = |cards: [CardId; 3]| -> Vec<ObjectView> {
        let mut objects = board();
        objects.extend(cards.iter().zip(10..).map(|(card, handle)| {
            object(handle, *card, Seat::Play, Place::Library { position: None })
        }));
        objects
    };
    let first = library([BOLT, GOBLIN, MOUNTAIN]);
    let second = library([MOUNTAIN, BOLT, GOBLIN]);
    assert_eq!(tally(&burn(), &first), tally(&burn(), &second));
    assert_eq!(tally(&burn(), &first), tally(&burn(), &board()));
}

/// Two opponent lists that share the revealed cards. The view holds the
/// opponent's revealed cards and its public counts, so every other card of
/// either list is invisible to the encoder.
#[test]
fn substituting_the_opponents_unrevealed_cards_changes_nothing() {
    let opponent_view = |hidden_hand: [CardId; 2]| {
        let mut objects = board();
        objects.push(object(3, OPPONENT_SPELL, Seat::Draw, Place::Graveyard));
        let revealed = revealed(&objects);
        assert!(revealed
            .entries()
            .all(|(card, _)| !hidden_hand.contains(&card)));
        encoded(
            &view(objects.clone(), tally(&burn(), &objects), revealed),
            yes_no(),
        )
    };
    assert_eq!(
        opponent_view([OPPONENT_HIDDEN_A, OPPONENT_HIDDEN_A]),
        opponent_view([OPPONENT_HIDDEN_B, OPPONENT_HIDDEN_A])
    );
}
