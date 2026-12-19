//! Rows in the shape the server saved before definitions were stored by
//! name: each card embeds its definition and writes every field. Each row
//! holds one kind of object that is more than a card in a zone.
//!
//! No build from before the change wrote these files. The engine of a
//! build that stores cards by name played each game, and `embedded_row`
//! of that build wrote it. So the tests here pin the embedded shape
//! against the build that made the fixtures, and do not prove that an
//! older build reads them. `older_build_row` compares their field names
//! with a row that an older build did write.

use std::collections::BTreeSet;

use mtg_engine::game::card::{write_as, CardDefinition, CardInstance, WriteShape};
use mtg_engine::game::stack::StackEntryKind;
use mtg_engine::game::state::{lore_counter, GameState};
use serde_json::{json, Map, Value};

use super::{load, row};

const SPREE: &str = "Shattering Spree";
const SHADOWSPEAR: &str = "Shadowspear";
const LIONS: &str = "Savannah Lions";
const KAITO: &str = "Kaito, Bane of Nightmares";
const AVENGER: &str = "Ajani, Nacatl Avenger";
const PARIAH: &str = "Ajani, Nacatl Pariah";
const URZAS_SAGA: &str = "Urza's Saga";
const KAITO_LOYALTY: u32 = 5;
const AVENGER_LOYALTY: u32 = 3;
const LORE_COUNTERS: u32 = 2;
pub(super) const DEFINITION_FIELD: &str = "definition";
pub(super) const OBJECTS_FIELD: &str = "objects";

/// A row, and what the game in it must still hold once it is loaded.
pub(super) struct EmbeddedRow {
    pub(super) name: &'static str,
    json: &'static str,
    holds: fn(&GameState),
}

pub(super) const ROWS: [EmbeddedRow; 6] = [
    EmbeddedRow {
        name: "a copied spell on the stack",
        json: include_str!("../fixtures/embedded_copied_spell.json"),
        holds: holds_a_copied_spell,
    },
    EmbeddedRow {
        name: "an equipped permanent",
        json: include_str!("../fixtures/embedded_equipped_permanent.json"),
        holds: holds_an_equipped_permanent,
    },
    EmbeddedRow {
        name: "an emblem",
        json: include_str!("../fixtures/embedded_emblem.json"),
        holds: holds_an_emblem,
    },
    EmbeddedRow {
        name: "a transformed double-faced card",
        json: include_str!("../fixtures/embedded_transformed_card.json"),
        holds: holds_a_transformed_card,
    },
    EmbeddedRow {
        name: "a token copy",
        json: include_str!("../fixtures/embedded_token_copy.json"),
        holds: holds_a_token_copy,
    },
    EmbeddedRow {
        name: "a Saga with lore counters",
        json: include_str!("../fixtures/embedded_saga.json"),
        holds: holds_a_saga,
    },
];

impl EmbeddedRow {
    pub(super) fn value(&self) -> Value {
        serde_json::from_str(self.json).expect("the fixture is JSON")
    }
}

/// A card in the shape that embeds its definition and writes every field.
fn embedded_card(card: &CardInstance) -> Value {
    let definition = |face: &CardDefinition| serde_json::to_value(face).expect("serializes");
    json!({
        "id": card.id,
        "owner": card.owner,
        "controller": card.controller,
        "definition": definition(&card.definition),
        "tapped": card.tapped,
        "summoning_sick": card.summoning_sick,
        "damage_marked": card.damage_marked,
        "counters": card.counters,
        "keywords": card.keywords.iter().collect::<Vec<_>>(),
        "loyalty_counters": card.loyalty_counters,
        "defense_counters": card.defense_counters,
        "damaged_by_deathtouch": card.damaged_by_deathtouch,
        "zone_timestamp": card.zone_timestamp,
        "protector": card.protector,
        "transformed": card.transformed,
        "other_face": card.other_face.as_deref().map(definition),
        "attached_to": card.attached_to,
        "is_copy": card.is_copy,
        "is_bestowed": card.is_bestowed,
        "is_emblem": card.is_emblem,
    })
}

/// The row in the shape that embeds every definition in full.
pub(super) fn embedded_row(state: &GameState) -> Value {
    let mut row = row(state);
    row[OBJECTS_FIELD] = state
        .objects
        .iter()
        .map(|(id, card)| (id.to_string(), embedded_card(card)))
        .collect::<Map<String, Value>>()
        .into();
    row
}

/// The path of the first value of `old` that `new` lacks or holds
/// differently. A field that only `new` has is not a loss, so a field added
/// to the state after the row was saved does not count.
pub(super) fn first_loss(old: &Value, new: &Value, path: &str) -> Option<String> {
    match (old, new) {
        (Value::Object(old), Value::Object(new)) => old.iter().find_map(|(key, value)| {
            let path = format!("{path}.{key}");
            match new.get(key) {
                Some(found) => first_loss(value, found, &path),
                None => Some(path),
            }
        }),
        (Value::Array(old), Value::Array(new)) if old.len() == new.len() => old
            .iter()
            .zip(new)
            .enumerate()
            .find_map(|(index, (old, new))| first_loss(old, new, &format!("{path}[{index}]"))),
        _ => (old != new).then(|| path.to_string()),
    }
}

fn cards_named<'a>(state: &'a GameState, name: &str) -> Vec<&'a CardInstance> {
    state
        .objects
        .values()
        .filter(|card| card.definition.name == name)
        .collect()
}

fn card_named<'a>(state: &'a GameState, name: &str) -> &'a CardInstance {
    let cards = cards_named(state, name);
    assert_eq!(cards.len(), 1, "cards named {name}");
    cards[0]
}

fn is_on_stack(state: &GameState, card: &CardInstance) -> bool {
    state
        .stack
        .entries()
        .iter()
        .any(|entry| entry.id == card.id)
}

// CR 707.10: a copy of a spell is on the stack and has no card.
fn holds_a_copied_spell(state: &GameState) {
    let (copies, cards): (Vec<_>, Vec<_>) = cards_named(state, SPREE)
        .into_iter()
        .partition(|card| card.is_copy);
    assert_eq!((copies.len(), cards.len()), (1, 1));
    assert!(is_on_stack(state, copies[0]));
    assert!(is_on_stack(state, cards[0]));
}

fn holds_an_equipped_permanent(state: &GameState) {
    let spear = card_named(state, SHADOWSPEAR);
    let lions = card_named(state, LIONS);
    assert_eq!(state.equipped_creature(spear.id), Some(lions.id));
}

// CR 114.1: an emblem is in the command zone and has only abilities.
fn holds_an_emblem(state: &GameState) {
    let emblems: Vec<&CardInstance> = state
        .objects
        .values()
        .filter(|card| card.is_emblem)
        .collect();
    assert_eq!(emblems.len(), 1);
    assert_eq!(state.command, BTreeSet::from([emblems[0].id]));
    assert!(!emblems[0].definition.abilities.static_abilities.is_empty());
    assert_eq!(card_named(state, KAITO).total_loyalty(), KAITO_LOYALTY);
}

fn holds_a_transformed_card(state: &GameState) {
    let ajani = card_named(state, AVENGER);
    assert!(ajani.transformed);
    assert!(state.battlefield.contains(&ajani.id));
    assert_eq!(ajani.loyalty_counters, AVENGER_LOYALTY);
    let other_face = ajani.other_face.as_deref().expect("the face that is down");
    assert_eq!(other_face.name, PARIAH);
}

// CR 707.2: the token has the copiable values of the card it copies.
fn holds_a_token_copy(state: &GameState) {
    let (tokens, cards): (Vec<_>, Vec<_>) = cards_named(state, LIONS)
        .into_iter()
        .partition(|card| card.is_token());
    assert_eq!((tokens.len(), cards.len()), (1, 1));
    assert!(state.battlefield.contains(&tokens[0].id));
    assert_eq!(tokens[0].definition.power, cards[0].definition.power);
}

// CR 714.2b: the second lore counter put chapter II on the stack.
fn holds_a_saga(state: &GameState) {
    let saga = card_named(state, URZAS_SAGA);
    assert_eq!(saga.counter_count(&lore_counter()), LORE_COUNTERS);
    let chapters_on_stack = state
        .stack
        .entries()
        .iter()
        .filter(|entry| {
            matches!(
                entry.kind,
                StackEntryKind::Ability { source_id, triggered: true, .. } if source_id == saga.id
            )
        })
        .count();
    assert_eq!(chapters_on_stack, 1);
}

pub(super) fn fields(object: &Value) -> BTreeSet<&String> {
    object.as_object().expect("an object").keys().collect()
}

#[test]
fn every_card_in_a_fixture_embeds_its_definition_and_writes_every_field() {
    for fixture in &ROWS {
        let embedded = fixture.value();
        let loaded = load(embedded.clone());
        let objects = embedded[OBJECTS_FIELD]
            .as_object()
            .expect("objects is a map");
        assert_eq!(objects.len(), loaded.objects.len(), "{}", fixture.name);
        for card in loaded.objects.values() {
            let object = &objects[&card.id.to_string()];
            assert_eq!(
                fields(object),
                fields(&embedded_card(card)),
                "{}: object {}",
                fixture.name,
                card.id
            );
            assert!(
                object[DEFINITION_FIELD].is_object(),
                "{}: object {}",
                fixture.name,
                card.id
            );
        }
    }
}

#[test]
fn an_embedded_row_loads_with_nothing_lost() {
    for fixture in &ROWS {
        let embedded = fixture.value();

        let loaded = load(embedded.clone());

        assert_eq!(
            first_loss(&embedded, &embedded_row(&loaded), ""),
            None,
            "{}",
            fixture.name
        );
        (fixture.holds)(&loaded);
    }
}

#[test]
fn an_embedded_row_round_trips_through_the_shape_stored_by_name() {
    let _by_name = write_as(WriteShape::ByName);
    for fixture in &ROWS {
        let embedded = fixture.value();
        let stored = row(&load(embedded.clone()));
        assert_ne!(stored, embedded, "{}", fixture.name);

        let reloaded = load(stored.clone());

        assert_eq!(row(&reloaded), stored, "{}", fixture.name);
        assert_eq!(
            first_loss(&embedded, &embedded_row(&reloaded), ""),
            None,
            "{}",
            fixture.name
        );
        (fixture.holds)(&reloaded);
    }
}
