//! Small hand-built views for the deck token, grouping and leak tests.

use mtg_bots_contract::encode::{canonicalize, encode};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{DeckList, ListCopies, OwnList, RevealedCards};
use mtg_bots_contract::tensors::ObsRow;
use mtg_bots_contract::view::{
    Candidate, CandidateValues, Counters, DecisionPoint, Handle, ManaPool, ObjectView, Place,
    PlayerView, PublicView,
};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Phase, Seat, Section};

pub const LIFE: i32 = 20;
pub const HAND: u16 = 7;
pub const LIBRARY: u16 = 53;
pub const TURN: u16 = 2;

pub fn player() -> PlayerView {
    PlayerView {
        life: LIFE,
        mana_pool: ManaPool::default(),
        hand_size: HAND,
        library_size: LIBRARY,
        spells_cast_this_turn: 0,
        lands_played_this_turn: 0,
        poison: 0,
        energy: 0,
        mulligans: 0,
    }
}

pub fn object(handle: u32, card: CardId, controller: Seat, place: Place) -> ObjectView {
    ObjectView {
        handle: Handle(handle),
        card,
        controller,
        owner: controller,
        is_token: false,
        is_land: false,
        transformed: false,
        counters: Counters::default(),
        chosen_color: None,
        has_linked_effect: false,
        place,
    }
}

pub fn untapped() -> Place {
    Place::Battlefield {
        tapped: false,
        summoning_sick: false,
        face_down: false,
        creature: None,
        attached_to: None,
        combat: None,
    }
}

pub fn view(
    objects: Vec<ObjectView>,
    own_list: OwnList,
    opponent_revealed: RevealedCards,
) -> PublicView {
    PublicView {
        seat: Seat::Play,
        turn: TURN,
        turns_remaining: TURN,
        phase: Phase::PrecombatMain,
        active_player: Seat::Play,
        priority: Seat::Play,
        players: [player(), player()],
        objects,
        own_list,
        opponent_revealed,
        prefix: vec![],
    }
}

/// A yes or no decision, which references nothing.
pub fn yes_no() -> DecisionPoint {
    let candidate = |kind| Candidate {
        kind,
        card: None,
        refs: [None, None],
        values: CandidateValues::default(),
    };
    DecisionPoint {
        kind: DecisionKind::YesNo,
        candidates: vec![candidate(CandKind::Yes), candidate(CandKind::No)],
    }
}

pub fn encoded(view: &PublicView, mut point: DecisionPoint) -> ObsRow {
    canonicalize(view, &mut point).expect("the point is canonical");
    encode(view, &point).expect("the view encodes")
}

/// The agent's deck tokens for `list` when the agent sees one copy for each
/// item of `seen`.
pub fn own_list(list: &DeckList, seen: &[(Section, CardId)]) -> OwnList {
    let copies = list
        .entries()
        .flat_map(|(section, card, count)| (0..count).map(move |copy| (section, card, copy)))
        .map(|key| (key, key.0, key.1));
    let copies = ListCopies::new(copies).expect("the list is narrow");
    copies.tally(|(section, card, copy), _| {
        let wanted = seen
            .iter()
            .filter(|(seen_section, seen_card)| seen_section == section && seen_card == card)
            .count();
        usize::from(*copy) < wanted
    })
}
