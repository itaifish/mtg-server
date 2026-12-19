//! The bot contract's id tables in `bots/contract` must name every card and
//! deck the soak plays. When a test here fails, run
//! `python3 bots/contract/scripts/update_ids.py` to append the new rows.

use mtg_bots_contract::ids::{CardTable, DeckTable};

use super::matchup::{every_deck_pair, listed_cards, Deck};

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
fn every_soak_deck_has_a_contract_id() {
    let table = DeckTable::embedded().expect("deck_ids.csv matches its lock");
    let missing: Vec<&str> = every_deck_pair()
        .into_iter()
        .map(|pair| pair.first)
        .map(Deck::preset_id)
        .filter(|slug| table.id(slug).is_none())
        .collect();
    assert!(missing.is_empty(), "deck_ids.csv has no id for {missing:?}");
}
