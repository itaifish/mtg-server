//! The rules for an entry of `RETIRED`. `Faces::build` drops an entry that
//! breaks one without an error, so these tests are what stops it. The
//! real table has no entry yet, so tables that break each rule show that
//! `broken_rules` reports it.

use std::collections::BTreeSet;

use crate::cards::{registry_cards, RetiredName, Retirement, RETIRED};
use crate::game::card::CardDefinition;

use super::tests_faces::{
    card, double_faced, registry, removed_card, DAY, DAY_BACK_POWER, KEPT, KEPT_POWER, OLD_NAME,
    RENAMED_AND_REMOVED, RENAMED_TO_NOTHING, RETIRED_NAME_IN_USE, SHARED_BACK, UNKNOWN_TARGET,
};
use super::{Faces, FACES};

static RETIRED_BACK_FACE_NAME: [RetiredName; 1] = [RetiredName {
    name: SHARED_BACK,
    retirement: Retirement::Removed(removed_card),
}];

static RENAMED_TO_A_RETIRED_NAME: [RetiredName; 2] = [
    RetiredName {
        name: OLD_NAME,
        retirement: Retirement::Removed(removed_card),
    },
    RetiredName {
        name: DAY,
        retirement: Retirement::RenamedTo(OLD_NAME),
    },
];

static RETIRED_TWICE: [RetiredName; 2] = [
    RetiredName {
        name: OLD_NAME,
        retirement: Retirement::RenamedTo(KEPT),
    },
    RetiredName {
        name: OLD_NAME,
        retirement: Retirement::Removed(removed_card),
    },
];

/// One line for each rule that an entry of `retired` breaks with the
/// registry `cards`:
/// - The name is not the name of a registry card or of a back face.
/// - `RenamedTo` names a registry card.
/// - No two entries have the same name.
fn broken_rules(cards: &[CardDefinition], retired: &[RetiredName]) -> Vec<String> {
    let fronts: BTreeSet<&str> = cards.iter().map(|card| card.name.as_str()).collect();
    let backs = cards
        .iter()
        .filter_map(|card| card.back_face.as_deref())
        .map(|back| back.name.as_str());
    let faces: BTreeSet<&str> = fronts.iter().copied().chain(backs).collect();
    let mut seen = BTreeSet::new();
    let mut broken = Vec::new();
    for entry in retired {
        if faces.contains(entry.name) {
            broken.push(format!("{:?} is retired and in the registry", entry.name));
        }
        if let Retirement::RenamedTo(target) = entry.retirement {
            if !fronts.contains(target) {
                broken.push(format!(
                    "{:?} is renamed to {target:?}, which is no registry card",
                    entry.name
                ));
            }
        }
        if !seen.insert(entry.name) {
            broken.push(format!("{:?} is retired twice", entry.name));
        }
    }
    broken
}

fn kept_card() -> &'static [CardDefinition] {
    registry(vec![card(KEPT, KEPT_POWER)])
}

#[test]
fn the_retired_table_breaks_no_rule() {
    assert_eq!(
        broken_rules(registry_cards(), &RETIRED),
        Vec::<String>::new()
    );
}

#[test]
fn every_retired_name_loads() {
    for entry in &RETIRED {
        assert!(FACES.load(entry.name).is_some(), "{:?}", entry.name);
    }
}

#[test]
fn a_table_that_follows_the_rules_breaks_none_and_every_name_in_it_loads() {
    let cards = kept_card();

    assert_eq!(
        broken_rules(cards, &RENAMED_AND_REMOVED),
        Vec::<String>::new()
    );
    let faces = Faces::build(cards, &RENAMED_AND_REMOVED);
    for entry in &RENAMED_AND_REMOVED {
        assert!(faces.load(entry.name).is_some(), "{:?}", entry.name);
    }
}

#[test]
fn a_retired_name_that_a_registry_card_has_breaks_a_rule() {
    let broken = broken_rules(kept_card(), &RETIRED_NAME_IN_USE);

    assert_eq!(broken, [format!("{KEPT:?} is retired and in the registry")]);
}

#[test]
fn a_retired_name_that_a_back_face_has_breaks_a_rule() {
    let cards = registry(vec![double_faced(DAY, DAY_BACK_POWER)]);

    let broken = broken_rules(cards, &RETIRED_BACK_FACE_NAME);

    assert_eq!(
        broken,
        [format!("{SHARED_BACK:?} is retired and in the registry")]
    );
}

#[test]
fn a_rename_to_a_name_the_registry_lacks_breaks_a_rule() {
    let broken = broken_rules(kept_card(), &RENAMED_TO_NOTHING);

    assert_eq!(
        broken,
        [format!(
            "{OLD_NAME:?} is renamed to {UNKNOWN_TARGET:?}, which is no registry card"
        )]
    );
}

#[test]
fn a_rename_to_another_retired_name_breaks_a_rule() {
    let broken = broken_rules(kept_card(), &RENAMED_TO_A_RETIRED_NAME);

    assert_eq!(
        broken,
        [format!(
            "{DAY:?} is renamed to {OLD_NAME:?}, which is no registry card"
        )]
    );
}

#[test]
fn a_name_retired_twice_breaks_a_rule() {
    let broken = broken_rules(kept_card(), &RETIRED_TWICE);

    assert_eq!(broken, [format!("{OLD_NAME:?} is retired twice")]);
}
