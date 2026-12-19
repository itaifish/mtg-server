use mtg_bots_contract::constants::POSTERIOR_OTHER_SLOT;
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::{
    decklist_sha256, CardId, CardTable, DeckTable, Lock, TableStamp, Tables,
};

const CARD_CSV: &str = include_str!("../../../card_ids.csv");
const CARD_LOCK: &str = include_str!("../../../card_ids.lock");
const DECK_CSV: &str = include_str!("../../../deck_ids.csv");
const DECK_LOCK: &str = include_str!("../../../deck_ids.lock");
const RENAMED_ROW: usize = 5;

fn lines() -> Vec<String> {
    CARD_CSV.lines().map(|line| format!("{line}\n")).collect()
}

#[test]
fn the_committed_tables_match_their_locks() {
    let tables = Tables::embedded();
    assert_eq!(tables.cards.name(CardId::PAD), Some("<pad>"));
    assert_eq!(tables.cards.name(CardId::UNKNOWN), Some("<unknown>"));
    assert_eq!(
        tables.cards.table().len(),
        Lock::parse(CARD_LOCK).expect("valid").rows
    );
    assert!(tables.decks.table().len() < POSTERIOR_OTHER_SLOT);
    let storm = tables
        .decks
        .latest("ruby-storm")
        .expect("Ruby Storm has an id");
    assert_eq!(tables.decks.slug(storm), Some("ruby-storm"));
    assert!(tables.cards.token("Eldrazi Spawn").is_some());
    assert!(tables.cards.creature_type("Eldrazi").is_some());
}

#[test]
fn names_with_commas_round_trip() {
    let cards = &Tables::embedded().cards;
    let id = cards.id("Ajani, Nacatl Pariah").expect("a listed card");
    assert_eq!(cards.name(id), Some("Ajani, Nacatl Pariah"));
}

#[test]
fn a_deck_id_needs_the_exact_decklist() {
    let decks = DeckTable::parse(DECK_CSV, DECK_LOCK).expect("valid");
    let first_row = DECK_CSV.lines().nth(1).expect("a deck row");
    let fields: Vec<&str> = first_row.split(',').collect();
    assert!(decks.id(fields[1], fields[2]).is_some());
    assert!(decks
        .id(fields[1], &decklist_sha256(&[("Mountain", 60)], &[]))
        .is_none());
}

#[test]
fn the_decklist_hash_ignores_entry_order_but_not_counts_or_sections() {
    let main = [("Mountain", 20), ("Lightning Bolt", 4)];
    let reversed = [("Lightning Bolt", 4), ("Mountain", 20)];
    assert_eq!(decklist_sha256(&main, &[]), decklist_sha256(&reversed, &[]));
    assert_ne!(
        decklist_sha256(&main, &[]),
        decklist_sha256(&[("Mountain", 19), ("Lightning Bolt", 4)], &[])
    );
    assert_ne!(
        decklist_sha256(&main, &[]),
        decklist_sha256(&[("Mountain", 20)], &[("Lightning Bolt", 4)])
    );
}

#[test]
fn a_changed_row_fails() {
    let mut lines = lines();
    lines[RENAMED_ROW] = format!("{} Renamed\n", lines[RENAMED_ROW].trim_end());
    let error = CardTable::parse(&lines.concat(), CARD_LOCK).expect_err("the lock catches an edit");
    assert!(matches!(error, ContractError::LockMismatch { .. }));
}

#[test]
fn a_moved_row_fails() {
    let mut lines = lines();
    let split = |line: &str| {
        line.split_once(',')
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .expect("csv")
    };
    let ((third_id, third_name), (fourth_id, fourth_name)) = (split(&lines[3]), split(&lines[4]));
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

#[test]
fn a_table_accepts_stamps_of_its_prefixes_only() {
    let table = Tables::embedded().cards.table();
    let full = table.stamp();
    let prefix = table
        .prefix_stamp(full.rows - 1)
        .expect("a shorter prefix exists");
    assert!(table.check(&full).is_ok());
    assert!(table.check(&prefix).is_ok());
    let renumbered = TableStamp {
        rows: prefix.rows,
        sha256: full.sha256.clone(),
    };
    assert!(matches!(
        table.check(&renumbered),
        Err(ContractError::TableMismatch { .. })
    ));
    let newer = TableStamp {
        rows: full.rows + 1,
        sha256: full.sha256,
    };
    assert!(matches!(
        table.check(&newer),
        Err(ContractError::NewerTable { .. })
    ));
}
