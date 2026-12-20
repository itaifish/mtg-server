//! What one seat of a synthetic table can see, as the `PublicView` the
//! environment would build. Handles come from a `HandleAllocator`, fed in
//! the order objects became public.

use std::collections::{BTreeMap, HashMap};

use mtg_bots_contract::handles::{HandleAllocator, Sighting};
use mtg_bots_contract::ids::CardId;
use mtg_bots_contract::lists::{OwnList, RevealedCards};
use mtg_bots_contract::view::{
    Combat, Creature, Handle, ObjectView, Place, PlayerView, PublicView, Ref,
};
use mtg_bots_contract::vocab::{RelativeSeat, Seat, Vocabulary};

use crate::synthetic::cards::{CardBook, CardKind};
use crate::synthetic::table::{EngineId, Table, TableCombat, TableObject, TableRef, TableZone};

/// What every observer can see about a new object, which orders handles
/// among objects that became public together: zone, controller and card.
type PublicKey = (u8, u8, u32);

/// The object as the observer sees it, before its handle is known.
struct Visible<'a> {
    object: &'a TableObject,
    card: CardId,
    /// For a library card, its position when the observer knows it.
    library_position: Option<u16>,
}

fn library_position(table: &Table, object: &TableObject) -> Option<usize> {
    table.libraries[object.owner.index()]
        .iter()
        .position(|engine| *engine == object.engine)
}

fn visible<'a>(table: &Table, observer: Seat, object: &'a TableObject) -> Option<Visible<'a>> {
    let library_position = match &object.zone {
        TableZone::Library => {
            if object.owner != observer {
                return None;
            }
            let position = library_position(table, object)?;
            if table.searching == Some(observer) {
                None
            } else if position < table.known_top[observer.index()] {
                Some(u16::try_from(position).ok()?)
            } else {
                return None;
            }
        }
        TableZone::Hand if object.owner != observer => return None,
        _ => None,
    };
    let hidden_face = matches!(object.zone, TableZone::Exile { face_down: true })
        && object.controller != observer;
    let card = if hidden_face {
        CardId::UNKNOWN
    } else {
        object.card
    };
    Some(Visible {
        object,
        card,
        library_position,
    })
}

fn public_key(visible: &Visible, observer: Seat) -> PublicKey {
    (
        visible.object.zone.zone().code(),
        RelativeSeat::of(visible.object.controller, observer).code(),
        visible.card.0,
    )
}

struct Resolver<'a> {
    handles: &'a HashMap<EngineId, Handle>,
}

impl Resolver<'_> {
    fn handle(&self, engine: EngineId) -> Option<Handle> {
        self.handles.get(&engine).copied()
    }

    fn reference(&self, reference: TableRef) -> Option<Ref> {
        match reference {
            TableRef::Player(seat) => Some(Ref::Player(seat)),
            TableRef::Object(engine) => self.handle(engine).map(Ref::Object),
        }
    }
}

fn place(table: &Table, book: &CardBook, visible: &Visible, resolver: &Resolver) -> Place {
    match &visible.object.zone {
        TableZone::Battlefield {
            tapped,
            summoning_sick,
            damage,
            attached_to,
            combat,
        } => {
            let creature = match book.traits(visible.object.card).kind {
                CardKind::Creature { power, toughness } => Some(Creature {
                    power: power + i32::from(visible.object.counters.plus_one),
                    toughness: toughness + i32::from(visible.object.counters.plus_one),
                    damage: *damage,
                }),
                _ => None,
            };
            let combat = combat.and_then(|combat| match combat {
                TableCombat::Attacking(target) => resolver.reference(target).map(Combat::Attacking),
                TableCombat::Blocking(attacker) => resolver
                    .handle(attacker)
                    .map(|attacker| Combat::Blocking { attacker }),
            });
            Place::Battlefield {
                tapped: *tapped,
                summoning_sick: *summoning_sick,
                face_down: false,
                creature,
                attached_to: attached_to.and_then(|engine| resolver.handle(engine)),
                combat,
            }
        }
        TableZone::Stack { kind, target } => Place::Stack {
            kind: *kind,
            position: table
                .stack
                .iter()
                .position(|engine| *engine == visible.object.engine)
                .and_then(|position| u16::try_from(position).ok())
                .expect("a stack object is on the stack"),
            first_target: target.and_then(|target| resolver.reference(target)),
        },
        TableZone::Hand => Place::Hand,
        TableZone::Library => Place::Library {
            position: visible.library_position,
        },
        TableZone::Graveyard => Place::Graveyard,
        TableZone::Exile { face_down } => Place::Exile {
            face_down: *face_down,
        },
    }
}

fn player(table: &Table, seat: Seat) -> PlayerView {
    let state = &table.players[seat.index()];
    let hand_size = table
        .objects
        .iter()
        .filter(|object| object.owner == seat && object.zone == TableZone::Hand)
        .count();
    PlayerView {
        life: state.life,
        mana_pool: state.pool,
        hand_size: u16::try_from(hand_size).expect("small"),
        library_size: u16::try_from(table.libraries[seat.index()].len()).expect("small"),
        spells_cast_this_turn: state.spells_cast_this_turn,
        lands_played_this_turn: state.lands_played_this_turn,
        poison: 0,
        energy: state.energy,
        mulligans: state.mulligans,
    }
}

/// The view of `observer`, with no prefix.
pub fn observe(table: &Table, observer: Seat, book: &CardBook) -> PublicView {
    let seen: Vec<Visible> = table
        .objects
        .iter()
        .filter_map(|object| visible(table, observer, object))
        .collect();
    let mut by_turn: BTreeMap<u16, Vec<Sighting<EngineId, PublicKey>>> = BTreeMap::new();
    for visible in &seen {
        by_turn
            .entry(visible.object.seen_at)
            .or_default()
            .push(Sighting {
                engine: visible.object.engine,
                public: public_key(visible, observer),
            });
    }
    let mut allocator = HandleAllocator::default();
    let mut handles = HashMap::new();
    for sightings in by_turn.values() {
        let assigned = allocator.observe(sightings);
        handles.extend(
            sightings
                .iter()
                .map(|sighting| sighting.engine)
                .zip(assigned),
        );
    }
    let resolver = Resolver { handles: &handles };
    let objects = seen
        .iter()
        .map(|visible| ObjectView {
            handle: handles[&visible.object.engine],
            card: visible.card,
            controller: visible.object.controller,
            owner: visible.object.owner,
            is_token: visible.object.is_token,
            is_land: book.traits(visible.object.card).kind == CardKind::Land,
            transformed: false,
            counters: visible.object.counters,
            chosen_color: None,
            has_linked_effect: visible.object.linked,
            place: place(table, book, visible, &resolver),
        })
        .collect();
    let mut opponent_revealed = RevealedCards::default();
    opponent_revealed.observe(
        seen.iter()
            .filter(|visible| {
                visible.object.owner != observer
                    && !visible.object.is_token
                    && !matches!(visible.object.zone, TableZone::Hand | TableZone::Library)
            })
            .map(|visible| visible.card),
    );
    PublicView {
        seat: observer,
        turn: table.turn,
        turns_remaining: table.turns_remaining(),
        phase: table.phase,
        active_player: table.active,
        priority: table.priority,
        players: [player(table, Seat::Play), player(table, Seat::Draw)],
        objects,
        own_list: OwnList::default(),
        opponent_revealed,
        prefix: Vec::new(),
    }
}
