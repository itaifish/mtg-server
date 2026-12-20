//! The bot contract's id tables in `bots/contract` must name every registry
//! card, every token and creature type those cards make, and every decklist
//! the soak plays. When a test here fails, run
//! `python3 bots/contract/scripts/update_ids.py`, with `--add` and the rows
//! the failure lists.

use std::collections::BTreeSet;

use mtg_bots_contract::ids::{
    decklist_sha256, CardTable, DeckTable, CREATURE_TYPE_PREFIX, TOKEN_PREFIX,
};
use serde_json::Value;

use super::matchup::listed_cards;
use crate::cards::registry_cards;
use crate::cards::tests_decklists::PRESET_DECKS;
use crate::cards::tokens::by_name as named_token;
use crate::game::card::CardType;

const DEFINED_TOKEN: &str = "Defined";
const NAMED_TOKEN: &str = "Named";
const NAME: &str = "name";
const CARD_TYPES: &str = "card_types";
const SUBTYPES: &str = "subtypes";
const CREATURE: &str = "Creature";

/// The name, card types and subtypes of a token definition in serialized
/// card JSON.
struct TokenFacts {
    name: String,
    is_creature: bool,
    subtypes: Vec<String>,
}

fn strings(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// Every token a card's abilities can create. The card definitions are
/// walked as JSON, because tokens sit deep inside effects of many shapes.
fn tokens_in(value: &Value, found: &mut Vec<TokenFacts>) {
    match value {
        Value::Object(map) => {
            if let Some(defined) = map.get(DEFINED_TOKEN).and_then(Value::as_object) {
                if let Some(name) = defined.get(NAME).and_then(Value::as_str) {
                    found.push(TokenFacts {
                        name: name.to_owned(),
                        is_creature: strings(defined.get(CARD_TYPES))
                            .iter()
                            .any(|kind| kind == CREATURE),
                        subtypes: strings(defined.get(SUBTYPES)),
                    });
                }
            }
            if let Some(token) = map
                .get(NAMED_TOKEN)
                .and_then(Value::as_str)
                .and_then(named_token)
            {
                found.push(TokenFacts {
                    name: token.name.clone(),
                    is_creature: token.card_types.contains(&CardType::Creature),
                    subtypes: token.subtypes.clone(),
                });
            }
            map.values().for_each(|child| tokens_in(child, found));
        }
        Value::Array(items) => items.iter().for_each(|child| tokens_in(child, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The `token:` and `creature_type:` rows the registry cards need.
fn engine_rows() -> BTreeSet<String> {
    let mut rows = BTreeSet::new();
    for card in registry_cards() {
        if card.card_types.contains(&CardType::Creature) {
            rows.extend(
                card.subtypes
                    .iter()
                    .map(|subtype| format!("{CREATURE_TYPE_PREFIX}{subtype}")),
            );
        }
        let mut tokens = vec![];
        tokens_in(
            &serde_json::to_value(card).expect("a card definition serializes"),
            &mut tokens,
        );
        for token in tokens {
            rows.insert(format!("{TOKEN_PREFIX}{}", token.name));
            if token.is_creature {
                rows.extend(
                    token
                        .subtypes
                        .iter()
                        .map(|subtype| format!("{CREATURE_TYPE_PREFIX}{subtype}")),
                );
            }
        }
    }
    rows
}

#[test]
fn every_listed_card_has_a_contract_id() {
    let table = CardTable::embedded().expect("card_ids.csv matches its lock");
    let missing: Vec<&str> = listed_cards()
        .into_iter()
        .filter(|name| table.id(name).is_none())
        .collect();
    assert!(missing.is_empty(), "card_ids.csv has no id for {missing:?}");
}

#[test]
fn every_registry_card_has_a_contract_id() {
    let table = CardTable::embedded().expect("card_ids.csv matches its lock");
    let mut missing: Vec<&str> = registry_cards()
        .iter()
        .map(|card| card.name.as_str())
        .filter(|name| table.id(name).is_none())
        .collect();
    missing.sort_unstable();
    assert!(
        missing.is_empty(),
        "card_ids.csv needs update_ids.py --add for {missing:?}"
    );
}

#[test]
fn every_token_and_creature_type_has_a_contract_id() {
    let table = CardTable::embedded().expect("card_ids.csv matches its lock");
    let rows = engine_rows();
    assert!(
        rows.iter().any(|row| row.starts_with(TOKEN_PREFIX)),
        "the listed cards make tokens"
    );
    let missing: Vec<&String> = rows.iter().filter(|row| table.id(row).is_none()).collect();
    assert!(
        missing.is_empty(),
        "card_ids.csv needs update_ids.py --add for {missing:?}"
    );
}

#[test]
fn every_preset_decklist_has_a_contract_id() {
    let table = DeckTable::embedded().expect("deck_ids.csv matches its lock");
    let missing: Vec<&str> = PRESET_DECKS
        .iter()
        .filter(|deck| {
            table
                .id(deck.id, &decklist_sha256(&deck.main, &deck.sideboard))
                .is_none()
        })
        .map(|deck| deck.id)
        .collect();
    assert!(
        missing.is_empty(),
        "deck_ids.csv has no row for the current list of {missing:?}"
    );
}
