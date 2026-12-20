//! `bots/contract/card_parts.csv` must hold the feature vector of every
//! distinct mode and activated ability of the card table's cards and
//! tokens, front and back faces, in card id order. Besides the modes a
//! spell is cast with and the abilities a card prints, a definition holds:
//! 1. the modes of a choice an ability makes as it resolves or goes on the
//!    stack (CR 700.2), keyed as a mode with that one effect;
//! 2. the activated abilities an effect of the card grants (CR 613.1f).
//!
//! Within one `features_version` the table only grows. With `MTG_CONTRACT_REGENERATE`
//! set, the test rewrites the table and its lock instead of comparing them,
//! and refuses to change a locked row unless `features_version` moved.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::PathBuf;

use mtg_bots_contract::constants::FEATURES_VERSION;
use mtg_bots_contract::features::{part_key, render_lock, CardFeatures, FeatureLock, PartKind};
use mtg_bots_contract::ids::CardTable;
use mtg_bots_contract::parts::{self, PartId};
use serde_json::Value;

use super::card_rows::{row_sources, RowSource};
use crate::game::ability::{all_activated, ActivatedAbility};
use crate::game::card::CardDefinition;
use crate::game::casting::Mode;
use crate::game::effect::extended::EffectMode;
use crate::game::zone::ZoneType;

const REGENERATE_VAR: &str = "MTG_CONTRACT_REGENERATE";
const CONTRACT_DIR: &str = "../bots/contract";
const TABLE_FILE: &str = "card_parts.csv";
const LOCK_FILE: &str = "card_parts.lock";
const LINE_END: char = '\n';
/// The serde names a definition holds nested parts under: the
/// `ExtendedEffect::ChooseModes` variant and its `modes` field, and the
/// `Modification::AddActivatedAbility` variant.
const CHOOSE_MODES: &str = "ChooseModes";
const MODES_FIELD: &str = "modes";
const GRANTED_ABILITY: &str = "AddActivatedAbility";
/// Captain James T. Kirk's trigger has a choice of three modes.
const MODAL_TRIGGER_CARD: &str = "Captain James T. Kirk";
const KIRK_MODES: usize = 3;
/// Urza's Saga grants two activated abilities with its chapters.
const GRANTING_CARD: &str = "Urza's Saga";
const SAGA_GRANTS: usize = 2;
/// CR 400.1: every zone a card can activate an ability from.
const ZONES: [ZoneType; 7] = [
    ZoneType::Library,
    ZoneType::Hand,
    ZoneType::Battlefield,
    ZoneType::Graveyard,
    ZoneType::Stack,
    ZoneType::Exile,
    ZoneType::Command,
];

fn contract_file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(CONTRACT_DIR)
        .join(name)
}

fn committed(name: &str) -> String {
    fs::read_to_string(contract_file(name)).unwrap_or_default()
}

fn regenerating() -> bool {
    env::var_os(REGENERATE_VAR).is_some()
}

/// Every card and token definition of the card table, in id order, each
/// followed by its back face.
fn definitions() -> Vec<CardDefinition> {
    let table = CardTable::embedded().expect("card_ids.csv matches its lock");
    let sources = row_sources(&table)
        .unwrap_or_else(|row| panic!("the registry has no definition for card table row {row:?}"));
    let mut out = vec![];
    for source in sources {
        let (RowSource::Card(value) | RowSource::Token(value)) = source else {
            continue;
        };
        let definition: CardDefinition =
            serde_json::from_value(value).expect("a serialized definition reads back");
        let back = definition.back_face.as_deref().cloned();
        out.push(definition);
        out.extend(back);
    }
    out
}

/// The modes of every choice of modes and the activated abilities every
/// grant in `value`, a serialized definition, holds, in the order the walk
/// meets them.
fn nested_parts(value: &Value, out: &mut Vec<(PartKind, Value)>) {
    match value {
        Value::Object(fields) => {
            for (key, child) in fields {
                match key.as_str() {
                    CHOOSE_MODES => {
                        let modes = child.get(MODES_FIELD).cloned().unwrap_or_default();
                        let modes: Vec<EffectMode> =
                            serde_json::from_value(modes).expect("a choice of modes reads back");
                        for mode in modes {
                            let mode = Mode::fixed(mode.label, mode.effect);
                            out.push((
                                PartKind::Mode,
                                serde_json::to_value(mode).expect("a mode serializes"),
                            ));
                        }
                    }
                    GRANTED_ABILITY => {
                        let ability: ActivatedAbility = serde_json::from_value(child.clone())
                            .expect("a granted ability reads back");
                        out.push((
                            PartKind::Ability,
                            serde_json::to_value(&ability).expect("an ability serializes"),
                        ));
                    }
                    _ => {}
                }
                nested_parts(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                nested_parts(item, out);
            }
        }
        _ => {}
    }
}

/// The parts of one definition: the modes it is cast with, the abilities
/// it has in each zone, then the nested modes and granted abilities.
fn definition_parts(definition: &CardDefinition) -> Vec<(PartKind, Value)> {
    let mut out = vec![];
    let modes = definition
        .casting
        .modes
        .iter()
        .flat_map(|modes| &modes.options);
    for mode in modes {
        out.push((
            PartKind::Mode,
            serde_json::to_value(mode).expect("a mode serializes"),
        ));
    }
    for zone in ZONES {
        for ability in all_activated(definition, zone) {
            out.push((
                PartKind::Ability,
                serde_json::to_value(&ability).expect("an ability serializes"),
            ));
        }
    }
    let serialized = serde_json::to_value(definition).expect("a definition serializes");
    nested_parts(&serialized, &mut out);
    out
}

/// Each distinct part, by key, in the order the definitions first have it.
fn parts() -> Vec<(String, CardFeatures)> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = vec![];
    for definition in definitions() {
        for (kind, value) in definition_parts(&definition) {
            let key = part_key(kind, &value);
            if seen.insert(key.clone()) {
                out.push((key, CardFeatures::of_part(kind, &value)));
            }
        }
    }
    out
}

/// The first locked row of the committed table the computed text changes,
/// when the lock is for this `features_version`.
fn changed_locked_row(text: &str) -> Option<usize> {
    let lock = FeatureLock::parse(&committed(LOCK_FILE)).ok()?;
    if lock.features_version != FEATURES_VERSION {
        return None;
    }
    let old = committed(TABLE_FILE);
    let mut old_rows = old.split(LINE_END).skip(1);
    let mut new_rows = text.split(LINE_END).skip(1);
    (0..lock.lock.rows).find(|_| old_rows.next() != new_rows.next())
}

#[test]
fn the_card_part_table_matches_the_registry() {
    let parts = parts();
    let text = parts::render(&parts);
    let rows = parts.len() + PartId::RESERVED_KEYS.len();
    if let Some(row) = changed_locked_row(&text) {
        panic!(
            "row {row} is in {LOCK_FILE} for features_version {FEATURES_VERSION}; an existing \
             row changes only with a features_version bump"
        );
    }
    let lock = render_lock(&text, rows);
    if regenerating() {
        fs::write(contract_file(TABLE_FILE), &text).expect("the contract directory is writable");
        fs::write(contract_file(LOCK_FILE), &lock).expect("the contract directory is writable");
    }
    let stale = format!("{TABLE_FILE} is stale; run the engine tests with {REGENERATE_VAR}=1");
    assert!(committed(TABLE_FILE) == text, "{stale}");
    assert!(committed(LOCK_FILE) == lock, "{stale}");
}

/// The same ability printed on two cards is one row, so a card the model has
/// not trained on shares the row of a trained card with that ability.
#[test]
fn two_cards_with_the_same_ability_share_its_row() {
    let parts = parts();
    let keys: HashSet<&str> = parts.iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys.len(), parts.len());
    let abilities: usize = definitions()
        .iter()
        .map(|definition| {
            ZONES
                .iter()
                .map(|zone| all_activated(definition, *zone).len())
                .sum::<usize>()
        })
        .sum();
    assert!(
        parts.len() < abilities,
        "{} parts from {abilities} printed abilities: no ability is shared",
        parts.len()
    );
}

fn named(name: &str) -> CardDefinition {
    definitions()
        .into_iter()
        .find(|definition| definition.name == name)
        .unwrap_or_else(|| panic!("the card table has {name}"))
}

/// The distinct parts of `kind` among `parts`.
fn kinds(parts: &[(PartKind, Value)], kind: PartKind) -> usize {
    parts
        .iter()
        .filter(|(found, _)| *found == kind)
        .map(|(found, value)| part_key(*found, value))
        .collect::<HashSet<_>>()
        .len()
}

/// A modal triggered ability's modes and the abilities a Saga's chapters
/// grant have rows, so a candidate that picks one reads what it does.
#[test]
fn nested_modes_and_granted_abilities_have_rows() {
    let table = parts::PartTable::parse(&committed(TABLE_FILE), &committed(LOCK_FILE))
        .expect("card_parts.csv matches its lock");
    let kirk = definition_parts(&named(MODAL_TRIGGER_CARD));
    assert_eq!(kinds(&kirk, PartKind::Mode), KIRK_MODES);
    let saga = definition_parts(&named(GRANTING_CARD));
    assert_eq!(kinds(&saga, PartKind::Ability), SAGA_GRANTS);
    for (kind, value) in kirk.iter().chain(&saga) {
        assert!(
            table.id(&part_key(*kind, value)) > PartId::UNKNOWN,
            "a nested part has a row"
        );
    }
}
