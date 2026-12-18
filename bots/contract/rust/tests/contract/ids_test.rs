use mtg_bots_contract::constants::MAX_DECKS;
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::{CardId, CardTable, DeckTable, Lock};

const CARD_CSV: &str = include_str!("../../../card_ids.csv");
const CARD_LOCK: &str = include_str!("../../../card_ids.lock");

fn lines() -> Vec<String> {
    CARD_CSV.lines().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_committed_tables_match_their_locks() {
    let cards = CardTable::embedded().expect("card_ids.csv matches its lock");
    assert_eq!(cards.name(CardId::PAD), Some("<pad>"));
    assert_eq!(cards.name(CardId::UNKNOWN), Some("<unknown>"));
    assert_eq!(
        cards.table().len(),
        Lock::parse(CARD_LOCK).expect("valid").rows
    );
    let decks = DeckTable::embedded().expect("deck_ids.csv matches its lock");
    assert!(decks.table().len() <= MAX_DECKS);
    let storm = decks.id("ruby-storm").expect("Ruby Storm has an id");
    assert_eq!(decks.slug(storm), Some("ruby-storm"));
}

#[test]
fn names_with_commas_round_trip() {
    let cards = CardTable::embedded().expect("valid");
    let id = cards.id("Ajani, Nacatl Pariah").expect("a listed card");
    assert_eq!(cards.name(id), Some("Ajani, Nacatl Pariah"));
}

#[test]
fn a_changed_row_fails() {
    let mut lines = lines();
    lines[5] = format!("{} Renamed\n", lines[5].trim_end());
    let error = CardTable::parse(&lines.concat(), CARD_LOCK).expect_err("the lock catches an edit");
    assert!(matches!(error, ContractError::LockMismatch { .. }));
}

#[test]
fn a_moved_row_fails() {
    let mut lines = lines();
    let (third_id, third_name) = lines[3]
        .split_once(',')
        .map(|(id, name)| (id.to_owned(), name.to_owned()))
        .expect("csv");
    let (fourth_id, fourth_name) = lines[4]
        .split_once(',')
        .map(|(id, name)| (id.to_owned(), name.to_owned()))
        .expect("csv");
    lines[3] = format!("{third_id},{fourth_name}");
    lines[4] = format!("{fourth_id},{third_name}");
    let error = CardTable::parse(&lines.concat(), CARD_LOCK).expect_err("the lock catches a move");
    assert!(matches!(error, ContractError::LockMismatch { .. }));
}

#[test]
fn an_appended_row_without_the_lock_fails() {
    let appended = format!("{CARD_CSV}{},New Card\n", lines().len() - 1);
    let error = CardTable::parse(&appended, CARD_LOCK).expect_err("the lock catches an append");
    assert!(matches!(error, ContractError::LockMismatch { .. }));
}

#[test]
fn an_id_out_of_order_fails() {
    let mut lines = lines();
    let name = lines[2]
        .split_once(',')
        .map(|(_, name)| name.to_owned())
        .expect("csv");
    lines[2] = format!("99,{name}");
    let error = CardTable::parse(&lines.concat(), CARD_LOCK).expect_err("ids follow rows");
    assert!(matches!(
        error,
        ContractError::IdOutOfOrder {
            id: 99,
            position: 1,
            ..
        }
    ));
}
