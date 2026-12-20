//! What one seat can see, built from the redaction rules of the server's
//! `conversions/game_state.rs`: both battlefields with face-down permanents
//! hidden from the other player, the stack, both graveyards, exile, the
//! command zone, the seat's hand, and the hidden cards a decision of that
//! seat shows it, such as the cards of a library search.

use std::collections::BTreeMap;

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::RevealedCards;
use mtg_bots_contract::view::{
    Candidate, Combat, Counters, Creature, ManaPool, ObjectView, Place, PlayerView, PublicView, Ref,
};
use mtg_bots_contract::vocab::{Color, Phase, Seat, StackKind, Vocabulary, Zone};
use mtg_engine::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use mtg_engine::game::counter::CounterKind;
use mtg_engine::game::mana::{Color as EngineColor, ManaPool as EnginePool, ManaPoolSlot};
use mtg_engine::game::phases_and_steps::{
    BeginningStep, CombatStep, EndingStep, Phase as EnginePhase,
};
use mtg_engine::game::stack::{SpellTarget, StackEntryKind};
use mtg_engine::game::state::{is_face_down, AttackTarget, DecisionKind, GameState, GameStatus};
use mtg_engine::game::zone::ZoneType;

use crate::handles::SeatHandles;
use crate::lists::{own_list, SeatCopies};
use crate::seats::Seats;

/// The contract color of each engine color.
const COLORS: [(EngineColor, Color); 5] = [
    (EngineColor::White, Color::White),
    (EngineColor::Blue, Color::Blue),
    (EngineColor::Black, Color::Black),
    (EngineColor::Red, Color::Red),
    (EngineColor::Green, Color::Green),
];

/// The contract phase of each engine step.
const PHASES: [(EnginePhase, Phase); 13] = [
    (EnginePhase::Beginning(BeginningStep::Untap), Phase::Untap),
    (EnginePhase::Beginning(BeginningStep::Upkeep), Phase::Upkeep),
    (EnginePhase::Beginning(BeginningStep::Draw), Phase::Draw),
    (EnginePhase::PrecombatMain, Phase::PrecombatMain),
    (
        EnginePhase::Combat(CombatStep::BeginningOfCombat),
        Phase::BeginningOfCombat,
    ),
    (
        EnginePhase::Combat(CombatStep::DeclareAttackers),
        Phase::DeclareAttackers,
    ),
    (
        EnginePhase::Combat(CombatStep::DeclareBlockers),
        Phase::DeclareBlockers,
    ),
    (
        EnginePhase::Combat(CombatStep::FirstStrikeDamage),
        Phase::FirstStrikeDamage,
    ),
    (
        EnginePhase::Combat(CombatStep::CombatDamage),
        Phase::CombatDamage,
    ),
    (
        EnginePhase::Combat(CombatStep::EndOfCombat),
        Phase::EndOfCombat,
    ),
    (EnginePhase::PostcombatMain, Phase::PostcombatMain),
    (EnginePhase::Ending(EndingStep::End), Phase::End),
    (EnginePhase::Ending(EndingStep::Cleanup), Phase::Cleanup),
];

pub(crate) fn contract_color(color: EngineColor) -> Color {
    COLORS
        .iter()
        .find(|(engine, _)| *engine == color)
        .map(|(_, contract)| *contract)
        .expect("COLORS lists every engine color")
}

fn contract_phase(state: &GameState) -> Phase {
    if state.status != GameStatus::InProgress || state.is_before_first_turn() {
        return Phase::Pregame;
    }
    PHASES
        .iter()
        .find(|(engine, _)| *engine == state.phase)
        .map(|(_, contract)| *contract)
        .expect("PHASES lists every engine step")
}

fn row(tables: &Tables, card: &CardInstance, definition: &CardDefinition) -> CardId {
    let name = &definition.name;
    let row = if card.is_token() {
        tables.cards.token(name)
    } else {
        tables.cards.id(name)
    };
    row.unwrap_or(CardId::UNKNOWN)
}

/// The face that is down while the back face of a double-faced card is up
/// (CR 712.2). `card_ids.csv` has a row for the front face only.
fn front_face(card: &CardInstance) -> Option<&CardDefinition> {
    card.other_face.as_deref().filter(|_| card.transformed)
}

/// The row of the card an object is now, or `<unknown>` for a name the table
/// does not hold. A double-faced card with its back face up is the row of
/// its front face.
pub(crate) fn card_id(tables: &Tables, card: &CardInstance) -> CardId {
    row(tables, card, front_face(card).unwrap_or(&card.definition))
}

/// The row of the card an object was printed as: the card a copy permanent
/// copies over (CR 707.2), or the front face of a transformed card. A token
/// and a spell copy (CR 707.10) were not printed as a card of the list, and
/// a face-down permanent is hidden, so they have none.
fn printed_card(tables: &Tables, card: &CardInstance) -> Option<CardId> {
    if card.is_token() || card.is_copy || is_face_down(card) {
        return None;
    }
    let printed = card
        .copied_card
        .as_deref()
        .or_else(|| front_face(card))
        .unwrap_or(&card.definition);
    Some(row(tables, card, printed)).filter(|row| *row != CardId::UNKNOWN)
}

/// A zone a seat looks into, with where it sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Where {
    Battlefield,
    /// 0 is the top of the stack.
    Stack(u16),
    Hand,
    Library,
    Graveyard,
    Exile,
    Command,
}

impl Where {
    fn zone(self) -> Zone {
        match self {
            Self::Battlefield => Zone::Battlefield,
            Self::Stack(_) => Zone::Stack,
            Self::Hand => Zone::Hand,
            Self::Library => Zone::Library,
            Self::Graveyard => Zone::Graveyard,
            Self::Exile => Zone::Exile,
            Self::Command => Zone::Command,
        }
    }
}

/// One object a seat can see. `id` is the card's object id, or the stack
/// entry's id for an ability on the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Visible {
    pub(crate) id: ObjectId,
    /// The card the object is, or the source of an ability.
    pub(crate) card_object: ObjectId,
    pub(crate) place: Where,
    pub(crate) card: CardId,
    pub(crate) controller: Seat,
    pub(crate) owner: Seat,
    /// The card the object was printed as, by `printed_card`.
    pub(crate) printed: Option<CardId>,
}

/// The public sort key that orders objects a seat first sees at the same
/// time: zone, then controller, then card, then stack position.
pub(crate) type PublicKey = (u8, u8, u32, u16);

impl Visible {
    pub(crate) fn public_key(&self) -> PublicKey {
        let position = match self.place {
            Where::Stack(position) => position,
            _ => 0,
        };
        (
            self.place.zone().code(),
            self.controller.code(),
            self.card.0,
            position,
        )
    }

    /// The card of the opponent's list this object shows the seat. A storm
    /// copy of the opponent's Grapeshot shows none. The opponent's Vesuva
    /// copying the seat's land shows Vesuva, and a transformed card shows its
    /// front face.
    pub(crate) fn reveals_opponent_list(&self, seat: Seat) -> Option<CardId> {
        self.printed
            .filter(|_| self.owner != seat && self.id == self.card_object)
    }
}

/// The cards a pending decision of `player_id` shows that player from a
/// hidden zone.
fn decision_cards(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    let Some(decision) = state
        .pending_decision
        .as_ref()
        .filter(|decision| decision.player_id == player_id)
    else {
        return vec![];
    };
    let mut cards: Vec<ObjectId> = decision.continuation.answer.revealed_cards().to_vec();
    match &decision.kind {
        DecisionKind::ChooseObjects {
            legal,
            reveal_hidden: true,
            ..
        } => cards.extend(legal.iter().filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })),
        DecisionKind::OrderObjects { objects } => cards.extend(objects.iter().copied()),
        _ => {}
    }
    cards
}

/// Every object `seat` can see now.
pub(crate) fn visible(
    state: &GameState,
    seats: &Seats,
    seat: Seat,
    tables: &Tables,
) -> Vec<Visible> {
    let player_id = seats.id(seat);
    let seat_of = |player: &str| seats.seat_of(player).unwrap_or(seat.opponent());
    let mut seen: Vec<Visible> = vec![];
    let mut push = |id: ObjectId, card_object: ObjectId, place: Where, hidden_face: bool| {
        let Some(card) = state.objects.get(&card_object) else {
            return;
        };
        if seen.iter().any(|known| known.id == id) {
            return;
        }
        let controller = seat_of(card.controller());
        let hidden = hidden_face && controller != seat;
        let card_row = if hidden {
            CardId::UNKNOWN
        } else {
            card_id(tables, card)
        };
        seen.push(Visible {
            id,
            card_object,
            place,
            card: card_row,
            controller,
            owner: seat_of(&card.owner),
            printed: printed_card(tables, card).filter(|_| !hidden),
        });
    };
    for object_id in &state.battlefield {
        let face_down = state.objects.get(object_id).is_some_and(is_face_down);
        push(*object_id, *object_id, Where::Battlefield, face_down);
    }
    let entries = state.stack.entries();
    for (index, entry) in entries.iter().enumerate() {
        let position = u16::try_from(entries.len() - 1 - index).unwrap_or(u16::MAX);
        match &entry.kind {
            StackEntryKind::Spell { object_id } => {
                push(*object_id, *object_id, Where::Stack(position), false);
            }
            StackEntryKind::Ability { source_id, .. } => {
                push(entry.id, *source_id, Where::Stack(position), false);
            }
        }
    }
    for (owner, zones) in &state.player_zones {
        for object_id in &zones.graveyard {
            push(*object_id, *object_id, Where::Graveyard, false);
        }
        if owner == player_id {
            for object_id in &zones.hand {
                push(*object_id, *object_id, Where::Hand, false);
            }
        }
    }
    for object_id in &state.exile {
        let face_down = state.objects.get(object_id).is_some_and(is_face_down);
        push(*object_id, *object_id, Where::Exile, face_down);
    }
    for object_id in &state.command {
        push(*object_id, *object_id, Where::Command, false);
    }
    for object_id in decision_cards(state, player_id) {
        let place = match state.find_zone(object_id).map(|(zone, _)| zone) {
            Some(ZoneType::Library) => Where::Library,
            Some(ZoneType::Hand) => Where::Hand,
            _ => continue,
        };
        push(object_id, object_id, place, false);
    }
    seen
}

fn pool_view(pool: &EnginePool) -> ManaPool {
    let amount = |slot: &ManaPoolSlot| {
        let restricted: u32 = slot.restricted.iter().map(|mana| mana.amount).sum();
        u16::try_from(slot.unrestricted + restricted).unwrap_or(u16::MAX)
    };
    ManaPool {
        white: amount(&pool.white),
        blue: amount(&pool.blue),
        black: amount(&pool.black),
        red: amount(&pool.red),
        green: amount(&pool.green),
        colorless: amount(&pool.colorless),
    }
}

fn small(value: impl TryInto<u16>) -> u16 {
    value.try_into().unwrap_or(u16::MAX)
}

fn player_view(state: &GameState, player_id: &str) -> PlayerView {
    let player = state.get_player(player_id);
    let zones = state.player_zones.get(player_id);
    let tracked =
        |counts: &BTreeMap<String, u32>| small(counts.get(player_id).copied().unwrap_or(0));
    PlayerView {
        life: player.map_or(0, |player| player.life_total),
        mana_pool: player.map_or_else(ManaPool::default, |player| pool_view(&player.mana_pool)),
        hand_size: small(zones.map_or(0, |zones| zones.hand.len())),
        library_size: small(zones.map_or(0, |zones| zones.library.len())),
        spells_cast_this_turn: tracked(&state.turn_trackers.spells_cast),
        lands_played_this_turn: tracked(&state.turn_trackers.lands_played),
        poison: small(player.map_or(0, |player| player.poison_counters)),
        energy: small(player.map_or(0, |player| player.energy)),
        mulligans: small(player.map_or(0, |player| player.pregame.mulligan_count)),
    }
}

fn counters(card: &CardInstance) -> Counters {
    let mut counters = Counters {
        loyalty: small(card.total_loyalty()),
        ..Counters::default()
    };
    for entry in &card.counters {
        let count = small(entry.count);
        match entry.counter_type.kind() {
            CounterKind::PowerToughness => {
                let up = entry
                    .counter_type
                    .pt_modifier()
                    .is_some_and(|modifier| modifier.power > 0);
                if up {
                    counters.plus_one = counters.plus_one.saturating_add(count);
                } else {
                    counters.minus_one = counters.minus_one.saturating_add(count);
                }
            }
            CounterKind::Loyalty => {}
            _ if entry.counter_type.is_record() => {}
            _ => counters.other = counters.other.saturating_add(count),
        }
    }
    counters
}

fn is_linked(state: &GameState, card: &CardInstance) -> bool {
    let records_link = card
        .counters
        .iter()
        .any(|entry| entry.counter_type.kind() == CounterKind::LinkedCard);
    records_link
        || state
            .exiled_until_leaves
            .iter()
            .any(|linked| linked.card.object_id == card.id)
}

/// Builds `ObjectView`s for the objects `seat` sees, with the seat's handles.
struct ObjectViews<'a> {
    state: &'a GameState,
    seats: &'a Seats,
    handles: &'a SeatHandles,
}

impl ObjectViews<'_> {
    fn reference(&self, target: &SpellTarget) -> Option<Ref> {
        match target {
            SpellTarget::Player(player_id) => self.seats.seat_of(player_id).map(Ref::Player),
            SpellTarget::Object(object_id) => self.handles.handle(*object_id).map(Ref::Object),
        }
    }

    fn combat(&self, object_id: ObjectId) -> Option<Combat> {
        let combat = self.state.combat.as_ref()?;
        if let Some(attacker) = combat
            .attackers
            .iter()
            .find(|attacker| attacker.object_id == object_id)
        {
            let target = match &attacker.target {
                AttackTarget::Player(player_id) => Ref::Player(self.seats.seat_of(player_id)?),
                AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => {
                    Ref::Object(self.handles.handle(*object_id)?)
                }
            };
            return Some(Combat::Attacking(target));
        }
        combat
            .blockers
            .iter()
            .find(|blocker| blocker.object_id == object_id && !blocker.removed)
            .and_then(|blocker| self.handles.handle(blocker.blocking))
            .map(|attacker| Combat::Blocking { attacker })
    }

    fn place(&self, visible: &Visible, card: &CardInstance) -> Place {
        match visible.place {
            Where::Battlefield => {
                let effective = self.state.effective_card(card.id);
                let creature = effective
                    .as_ref()
                    .filter(|effective| effective.is_creature())
                    .map(|effective| Creature {
                        power: effective.power.unwrap_or(0),
                        toughness: effective.toughness.unwrap_or(0),
                        damage: card.damage_marked,
                    });
                Place::Battlefield {
                    tapped: card.tapped,
                    summoning_sick: card.summoning_sick,
                    face_down: is_face_down(card),
                    creature,
                    attached_to: card
                        .attached_to
                        .and_then(|epoch| self.handles.handle(epoch.object_id)),
                    combat: self.combat(card.id),
                }
            }
            Where::Stack(position) => {
                let entry = self
                    .state
                    .stack
                    .entries()
                    .iter()
                    .find(|entry| entry.id == visible.id || matches!(entry.kind, StackEntryKind::Spell { object_id } if object_id == visible.id));
                let kind = match entry.map(|entry| &entry.kind) {
                    Some(StackEntryKind::Ability {
                        triggered: true, ..
                    }) => StackKind::TriggeredAbility,
                    Some(StackEntryKind::Ability { .. }) => StackKind::ActivatedAbility,
                    _ => StackKind::Spell,
                };
                Place::Stack {
                    kind,
                    position,
                    first_target: entry
                        .and_then(|entry| entry.targets.first())
                        .and_then(|target| self.reference(target)),
                }
            }
            Where::Hand => Place::Hand,
            Where::Library => Place::Library { position: None },
            Where::Graveyard => Place::Graveyard,
            Where::Exile => Place::Exile {
                face_down: is_face_down(card),
            },
            Where::Command => Place::Command,
        }
    }

    fn object(&self, visible: &Visible) -> Option<ObjectView> {
        let card = self.state.objects.get(&visible.card_object)?;
        let handle = self.handles.handle(visible.id)?;
        let is_ability = visible.id != visible.card_object;
        let is_land = !is_ability && card.definition.card_types.contains(&CardType::Land);
        Some(ObjectView {
            handle,
            card: visible.card,
            controller: visible.controller,
            owner: visible.owner,
            is_token: card.is_token(),
            is_land,
            transformed: !is_ability && front_face(card).is_some(),
            counters: if is_ability {
                Counters::default()
            } else {
                counters(card)
            },
            chosen_color: card
                .counters
                .iter()
                .find_map(|entry| entry.counter_type.chosen_color())
                .filter(|_| !is_ability)
                .map(contract_color),
            has_linked_effect: !is_ability && is_linked(self.state, card),
            place: self.place(visible, card),
        })
    }
}

/// The inputs of a view besides the game: who looks, with which handles,
/// the copies of the seat's list, and the picks of the current action.
pub(crate) struct ViewInputs<'a> {
    pub(crate) seats: &'a Seats,
    pub(crate) seat: Seat,
    pub(crate) handles: &'a SeatHandles,
    pub(crate) copies: &'a SeatCopies,
    pub(crate) tables: &'a Tables,
    pub(crate) turn_cap: u32,
    pub(crate) prefix: &'a [Candidate],
}

fn opponent_revealed(handles: &SeatHandles) -> RevealedCards {
    let mut revealed = RevealedCards::default();
    revealed.observe(handles.revealed());
    revealed
}

pub(crate) fn public_view(state: &GameState, inputs: &ViewInputs) -> PublicView {
    let ViewInputs {
        seats,
        seat,
        handles,
        copies,
        tables,
        turn_cap,
        prefix,
    } = *inputs;
    let views = ObjectViews {
        state,
        seats,
        handles,
    };
    let seen = visible(state, seats, seat, tables);
    let objects = seen
        .iter()
        .filter_map(|visible| views.object(visible))
        .collect();
    let in_progress = state.status == GameStatus::InProgress;
    let active_player = if in_progress {
        seats
            .seat_of(&state.active_player().id)
            .unwrap_or(Seat::Play)
    } else {
        Seat::Play
    };
    let priority = if in_progress {
        seats
            .seat_of(&state.priority_player().id)
            .unwrap_or(Seat::Play)
    } else {
        Seat::Play
    };
    let turn = state.turn_number;
    PublicView {
        seat,
        turn: small(turn),
        turns_remaining: small(turn_cap.saturating_sub(turn)),
        phase: contract_phase(state),
        active_player,
        priority,
        players: [
            player_view(state, seats.id(Seat::Play)),
            player_view(state, seats.id(Seat::Draw)),
        ],
        objects,
        own_list: own_list(state, seat, seats.id(seat), copies, &seen),
        opponent_revealed: opponent_revealed(handles),
        prefix: prefix.to_vec(),
    }
}
