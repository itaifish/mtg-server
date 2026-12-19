//! A new name goes out in two deploys, as `docs/runbook.md` says: the
//! first build reads the name and does not write it, and the second
//! writes it. Each test builds the `Faces` of both builds and reads the
//! rows of one with the other.

use crate::cards::{RetiredName, Retirement};
use crate::game::card::CardDefinition;

use super::tests_faces::{card, registry, KEPT, KEPT_POWER};
use super::Faces;

const NAME_BEFORE: &str = "Name Before";
const NAME_AFTER: &str = "Name After";
const RENAMED_POWER: i32 = 6;
const NEW_CARD: &str = "New Card";
const NEW_CARD_POWER: i32 = 7;

static NAME_AFTER_ANNOUNCED: [RetiredName; 1] = [RetiredName {
    name: NAME_AFTER,
    retirement: Retirement::RenamedTo(NAME_BEFORE),
}];

static NAME_BEFORE_RETIRED: [RetiredName; 1] = [RetiredName {
    name: NAME_BEFORE,
    retirement: Retirement::RenamedTo(NAME_AFTER),
}];

static NEW_CARD_ANNOUNCED: [RetiredName; 1] = [RetiredName {
    name: NEW_CARD,
    retirement: Retirement::Removed(new_card),
}];

fn new_card() -> CardDefinition {
    card(NEW_CARD, NEW_CARD_POWER)
}

#[test]
fn the_build_that_announces_a_rename_reads_the_new_name_and_writes_the_old_one() {
    let first = Faces::build(
        registry(vec![card(NAME_BEFORE, RENAMED_POWER)]),
        &NAME_AFTER_ANNOUNCED,
    );
    let second = Faces::build(
        registry(vec![card(NAME_AFTER, RENAMED_POWER)]),
        &NAME_BEFORE_RETIRED,
    );
    let renamed = second
        .load(NAME_AFTER)
        .expect("the card of the second build");
    assert_eq!(second.stored_name(&renamed), Some(NAME_AFTER));

    let read_by_first = first
        .load(NAME_AFTER)
        .expect("the first build reads the name");

    assert_eq!(read_by_first.power, Some(RENAMED_POWER));
    assert_eq!(first.stored_name(&read_by_first), Some(NAME_BEFORE));
    let read_by_second = second
        .load(NAME_BEFORE)
        .expect("the second build reads the old name");
    assert_eq!(second.stored_name(&read_by_second), Some(NAME_AFTER));
}

#[test]
fn the_build_that_announces_a_new_card_reads_it_and_no_registry_card_has_its_name() {
    let before = registry(vec![card(KEPT, KEPT_POWER)]);
    let first = Faces::build(before, &NEW_CARD_ANNOUNCED);
    let second = Faces::build(registry(vec![card(KEPT, KEPT_POWER), new_card()]), &[]);
    assert_eq!(second.stored_name(&new_card()), Some(NEW_CARD));

    let read_by_first = first
        .load(NEW_CARD)
        .expect("the first build reads the name");

    assert_eq!(read_by_first.power, Some(NEW_CARD_POWER));
    assert_eq!(first.stored_name(&read_by_first), Some(NEW_CARD));
    assert!(before.iter().all(|card| card.name != NEW_CARD));
}
