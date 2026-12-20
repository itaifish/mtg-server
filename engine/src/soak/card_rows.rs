//! What each row of the bot contract's card table describes, read from the
//! card registry: a card definition, a token definition, a creature type,
//! or one of the two reserved rows. The feature table and its collision
//! audit read the rows from here.

use std::collections::BTreeMap;

use mtg_bots_contract::ids::{CardId, CardTable, CREATURE_TYPE_PREFIX, TOKEN_PREFIX};
use serde_json::Value;

use crate::cards::tokens::by_name as named_token;
use crate::cards::{card_by_name, registry_cards};
use crate::game::card::CardDefinition;
use crate::game::effect::TokenDefinition;

const DEFINED_TOKEN: &str = "Defined";
const NAMED_TOKEN: &str = "Named";

/// The serialized definition behind one card table row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RowSource {
    Pad,
    UnknownCard,
    Card(Value),
    Token(Value),
    CreatureType(String),
}

/// A row of the card table the registry cannot describe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UndefinedRow {
    pub id: CardId,
    pub name: String,
}

fn serialized(card: &CardDefinition) -> Value {
    serde_json::to_value(card).expect("a card definition serializes")
}

/// Every token definition a card can create, found by walking its JSON,
/// because tokens sit deep inside effects of many shapes.
fn tokens_in(value: &Value, found: &mut Vec<TokenDefinition>) {
    match value {
        Value::Object(map) => {
            if let Some(defined) = map.get(DEFINED_TOKEN) {
                if let Ok(token) = serde_json::from_value::<TokenDefinition>(defined.clone()) {
                    found.push(token);
                }
            }
            if let Some(token) = map
                .get(NAMED_TOKEN)
                .and_then(Value::as_str)
                .and_then(named_token)
            {
                found.push(token);
            }
            map.values().for_each(|child| tokens_in(child, found));
        }
        Value::Array(items) => items.iter().for_each(|child| tokens_in(child, found)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Every token definition the registry's cards create, by token name, each
/// distinct definition once, in registry order.
pub(crate) fn registry_tokens() -> BTreeMap<String, Vec<Value>> {
    let mut tokens: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for card in registry_cards() {
        let mut found = vec![];
        tokens_in(&serialized(card), &mut found);
        for token in found {
            let name = token.name.clone();
            let definition = serialized(&CardDefinition::from(token));
            let known = tokens.entry(name).or_default();
            if !known.contains(&definition) {
                known.push(definition);
            }
        }
    }
    tokens
}

/// The source of every row of `table`, in id order. A token row takes the
/// first definition the registry gives that token name.
pub(crate) fn row_sources(table: &CardTable) -> Result<Vec<RowSource>, UndefinedRow> {
    let tokens = registry_tokens();
    (0..table.table().len())
        .map(|position| {
            let id = CardId(u32::try_from(position).expect("the card table fits a u32"));
            let name = table.name(id).expect("every id below len has a row");
            let undefined = || UndefinedRow {
                id,
                name: name.to_owned(),
            };
            if id == CardId::PAD {
                return Ok(RowSource::Pad);
            }
            if id == CardId::UNKNOWN {
                return Ok(RowSource::UnknownCard);
            }
            if let Some(token) = name.strip_prefix(TOKEN_PREFIX) {
                return tokens
                    .get(token)
                    .and_then(|definitions| definitions.first())
                    .cloned()
                    .map(RowSource::Token)
                    .ok_or_else(undefined);
            }
            if let Some(kind) = name.strip_prefix(CREATURE_TYPE_PREFIX) {
                return Ok(RowSource::CreatureType(kind.to_owned()));
            }
            card_by_name(name)
                .map(|card| RowSource::Card(serialized(card)))
                .ok_or_else(undefined)
        })
        .collect()
}
