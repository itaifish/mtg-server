//! `Faces` built from small card lists and retired tables that the real
//! registry does not hold.

use crate::cards::{RetiredName, Retirement};
use crate::game::card::CardDefinition;

use super::Faces;

pub(super) const DAY: &str = "Day Front";
const DUSK: &str = "Dusk Front";
pub(super) const SHARED_BACK: &str = "Shared Back";
pub(super) const DAY_BACK_POWER: i32 = 1;
const DUSK_BACK_POWER: i32 = 2;
pub(super) const KEPT: &str = "Kept Card";
pub(super) const KEPT_POWER: i32 = 3;
pub(super) const OLD_NAME: &str = "Old Name";
const REMOVED: &str = "Removed Card";
const REMOVED_POWER: i32 = 4;
pub(super) const UNKNOWN_TARGET: &str = "Never Registered";

pub(super) static RENAMED_AND_REMOVED: [RetiredName; 2] = [
    RetiredName {
        name: OLD_NAME,
        retirement: Retirement::RenamedTo(KEPT),
    },
    RetiredName {
        name: REMOVED,
        retirement: Retirement::Removed(removed_card),
    },
];

pub(super) static RETIRED_NAME_IN_USE: [RetiredName; 1] = [RetiredName {
    name: KEPT,
    retirement: Retirement::Removed(removed_card),
}];

pub(super) static RENAMED_TO_NOTHING: [RetiredName; 1] = [RetiredName {
    name: OLD_NAME,
    retirement: Retirement::RenamedTo(UNKNOWN_TARGET),
}];

pub(super) fn card(name: &str, power: i32) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        power: Some(power),
        ..Default::default()
    }
}

pub(super) fn double_faced(name: &str, back_power: i32) -> CardDefinition {
    CardDefinition {
        back_face: Some(Box::new(card(SHARED_BACK, back_power))),
        ..card(name, 0)
    }
}

pub(super) fn removed_card() -> CardDefinition {
    card(REMOVED, REMOVED_POWER)
}

pub(super) fn registry(cards: Vec<CardDefinition>) -> &'static [CardDefinition] {
    Box::leak(cards.into_boxed_slice())
}

fn power_of(faces: &Faces, name: &str) -> Option<i32> {
    faces.load(name).and_then(|definition| definition.power)
}

#[test]
fn a_back_face_name_loads_as_the_back_of_the_first_card_that_has_it() {
    let day_first = registry(vec![
        double_faced(DAY, DAY_BACK_POWER),
        double_faced(DUSK, DUSK_BACK_POWER),
    ]);
    let dusk_first = registry(vec![
        double_faced(DUSK, DUSK_BACK_POWER),
        double_faced(DAY, DAY_BACK_POWER),
    ]);

    let (day_first, dusk_first) = (Faces::build(day_first, &[]), Faces::build(dusk_first, &[]));

    assert_eq!(power_of(&day_first, SHARED_BACK), Some(DAY_BACK_POWER));
    assert_eq!(power_of(&dusk_first, SHARED_BACK), Some(DUSK_BACK_POWER));
}

#[test]
fn a_front_face_keeps_its_name_over_a_back_face() {
    let cards = registry(vec![
        double_faced(DAY, DAY_BACK_POWER),
        card(SHARED_BACK, KEPT_POWER),
    ]);

    let faces = Faces::build(cards, &[]);

    assert_eq!(power_of(&faces, SHARED_BACK), Some(KEPT_POWER));
}

#[test]
fn only_the_back_face_that_loads_under_the_name_is_stored_by_name() {
    let cards = registry(vec![
        double_faced(DAY, DAY_BACK_POWER),
        double_faced(DUSK, DUSK_BACK_POWER),
    ]);

    let faces = Faces::build(cards, &[]);

    let day_back = card(SHARED_BACK, DAY_BACK_POWER);
    let dusk_back = card(SHARED_BACK, DUSK_BACK_POWER);
    assert_eq!(faces.stored_name(&day_back), Some(SHARED_BACK));
    assert_eq!(faces.stored_name(&dusk_back), None);
}

#[test]
fn a_renamed_card_loads_under_its_old_name_and_is_stored_under_the_new_one() {
    let cards = registry(vec![card(KEPT, KEPT_POWER)]);

    let faces = Faces::build(cards, &RENAMED_AND_REMOVED);

    let loaded = faces.load(OLD_NAME).expect("the old name loads");
    assert_eq!(loaded.name, KEPT);
    assert_eq!(loaded.power, Some(KEPT_POWER));
    assert_eq!(faces.stored_name(&loaded), Some(KEPT));
}

#[test]
fn a_removed_card_loads_and_is_stored_under_its_name() {
    let cards = registry(vec![card(KEPT, KEPT_POWER)]);

    let faces = Faces::build(cards, &RENAMED_AND_REMOVED);

    let loaded = faces.load(REMOVED).expect("the removed card loads");
    assert_eq!(loaded.power, Some(REMOVED_POWER));
    assert_eq!(faces.stored_name(&loaded), Some(REMOVED));
}

#[test]
fn a_name_without_a_card_or_a_retired_entry_does_not_load() {
    let cards = registry(vec![card(KEPT, KEPT_POWER)]);

    let faces = Faces::build(cards, &[]);

    assert!(faces.load(OLD_NAME).is_none());
    assert!(faces.load(REMOVED).is_none());
}

#[test]
fn a_registry_card_keeps_its_name_over_a_retired_entry() {
    let cards = registry(vec![card(KEPT, KEPT_POWER)]);

    let faces = Faces::build(cards, &RETIRED_NAME_IN_USE);

    assert_eq!(power_of(&faces, KEPT), Some(KEPT_POWER));
}

#[test]
fn a_rename_to_a_name_the_registry_lacks_does_not_load() {
    let cards = registry(vec![card(KEPT, KEPT_POWER)]);

    let faces = Faces::build(cards, &RENAMED_TO_NOTHING);

    assert!(faces.load(OLD_NAME).is_none());
}

#[test]
fn the_fingerprint_is_the_same_for_the_same_cards() {
    let build = || {
        Faces::build(
            registry(vec![card(KEPT, KEPT_POWER), double_faced(DAY, 1)]),
            &RENAMED_AND_REMOVED,
        )
    };

    assert_eq!(build().fingerprint(), build().fingerprint());
}

#[test]
fn the_fingerprint_changes_with_a_definition_a_name_and_a_retired_entry() {
    let base = Faces::build(registry(vec![card(KEPT, KEPT_POWER)]), &[]);
    let edited = Faces::build(registry(vec![card(KEPT, KEPT_POWER + 1)]), &[]);
    let added = Faces::build(
        registry(vec![card(KEPT, KEPT_POWER), card(DAY, KEPT_POWER)]),
        &[],
    );
    let retired = Faces::build(registry(vec![card(KEPT, KEPT_POWER)]), &RENAMED_AND_REMOVED);

    let changed = [&edited, &added, &retired];
    for faces in changed {
        assert_ne!(faces.fingerprint(), base.fingerprint());
    }
}
