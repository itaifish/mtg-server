use super::*;

const ELDRAZI: &str = "Eldrazi";
const ELF: &str = "Elf";

fn chosen(rider: ChosenTypeRider) -> ManaRestriction {
    ManaRestriction::CreatureOfChosenType {
        creature_type: Some(ELDRAZI.into()),
        rider,
    }
}

fn creature_spell(creature_type: &str) -> SpendPurpose {
    SpendPurpose::Spell {
        is_creature: true,
        is_colorless_eldrazi: false,
        is_legendary: false,
        creature_types: vec![creature_type.into()],
    }
}

fn creature_ability(creature_type: &str) -> SpendPurpose {
    SpendPurpose::Ability {
        of_colorless_eldrazi: false,
        of_land: false,
        creature_types: vec![creature_type.into()],
    }
}

fn kindred_sorcery() -> SpendPurpose {
    SpendPurpose::Spell {
        is_creature: false,
        is_colorless_eldrazi: false,
        is_legendary: false,
        creature_types: vec![ELDRAZI.into()],
    }
}

// CR 106.6
#[test]
fn chosen_type_mana_pays_only_for_a_creature_spell_of_that_type() {
    let restriction = chosen(ChosenTypeRider::None);

    assert!(restriction.allows(&creature_spell(ELDRAZI)));
    assert!(!restriction.allows(&creature_spell(ELF)));
    assert!(!restriction.allows(&kindred_sorcery()));
    assert!(!restriction.allows(&creature_ability(ELDRAZI)));
    assert!(!restriction.allows(&SpendPurpose::Other));
}

#[test]
fn chosen_type_mana_with_no_type_chosen_pays_for_nothing() {
    let restriction = ManaRestriction::CreatureOfChosenType {
        creature_type: None,
        rider: ChosenTypeRider::OrCreatureAbility,
    };

    assert!(!restriction.allows(&creature_spell(ELDRAZI)));
    assert!(!restriction.allows(&creature_ability(ELDRAZI)));
}

#[test]
fn only_the_cavern_rider_makes_the_spell_uncounterable() {
    let spell = creature_spell(ELDRAZI);

    assert!(chosen(ChosenTypeRider::CantBeCountered).makes_uncounterable(&spell));
    assert!(!chosen(ChosenTypeRider::CantBeCountered).makes_uncounterable(&creature_spell(ELF)));
    assert!(!chosen(ChosenTypeRider::None).makes_uncounterable(&spell));
}

#[test]
fn only_the_courtyard_rider_pays_for_an_ability_of_a_creature_of_that_type() {
    let courtyard = chosen(ChosenTypeRider::OrCreatureAbility);

    assert!(courtyard.allows(&creature_ability(ELDRAZI)));
    assert!(!courtyard.allows(&creature_ability(ELF)));
    assert!(!chosen(ChosenTypeRider::CantBeCountered).allows(&creature_ability(ELDRAZI)));
}
