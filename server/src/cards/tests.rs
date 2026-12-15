use super::{all_card_names, card_by_name};
use crate::game::ability::all_activated;
use crate::game::zone::ZoneType;

#[test]
fn all_registered_cards_resolve() {
    for name in all_card_names() {
        assert!(card_by_name(name).is_some(), "card '{}' not found", name);
    }
}

#[test]
fn llanowar_elves_has_mana_ability() {
    let def = card_by_name("Llanowar Elves").unwrap();
    let activated = def.abilities.activated_in(ZoneType::Battlefield);
    assert_eq!(activated.len(), 1);
    assert!(activated[0].is_mana_ability);
}

#[test]
fn basic_lands_have_intrinsic_abilities() {
    let forest = card_by_name("Forest").unwrap();
    assert!(forest
        .abilities
        .activated_in(ZoneType::Battlefield)
        .is_empty());
    let all = all_activated(forest, ZoneType::Battlefield);
    assert_eq!(all.len(), 1);
    assert!(all[0].is_mana_ability);
}

#[test]
fn vanilla_creature_stats() {
    let bears = card_by_name("Grizzly Bears").unwrap();
    assert_eq!(bears.power, Some(2));
    assert_eq!(bears.toughness, Some(2));
    assert_eq!(bears.mana_cost.as_ref().unwrap().mana_value(), 2);
}
