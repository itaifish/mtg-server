use serde::Deserialize;

use super::card_by_name;
use super::tests_decklists::{GORYOS_MAIN, GORYOS_SIDEBOARD};

/// The Scryfall oracle id and oracle text of every card in the frozen list
/// (mtggoldfish deck 8062128). The deck adds no new card, so this pins the
/// text of the cards it borrows from other decks. Scryfall ends Quantum
/// Riddler's text at the warp cost, and the card and this table keep the
/// reminder text.
const ORACLE_JSON: &str = include_str!("fixtures/goryos_oracle.json");

#[derive(Deserialize)]
struct OracleRow {
    name: String,
    oracle_id: String,
    text: String,
}

fn oracle() -> Vec<OracleRow> {
    serde_json::from_str(ORACLE_JSON).expect("the Goryo's oracle table is valid JSON")
}

#[test]
fn every_goryos_card_carries_its_scryfall_oracle_text() {
    for row in oracle() {
        let name = &row.name;
        let card = card_by_name(name).unwrap_or_else(|| panic!("{name} is not registered"));
        assert_eq!(card.oracle_id, row.oracle_id, "{name}");
        assert_eq!(card.rules_text, row.text, "{name}");
    }
}

#[test]
fn the_oracle_table_names_every_card_of_the_frozen_goryos_list() {
    let oracle = oracle();
    for (name, _) in GORYOS_MAIN.iter().chain(GORYOS_SIDEBOARD.iter()) {
        assert!(oracle.iter().any(|row| row.name == *name), "{name}");
    }
}
