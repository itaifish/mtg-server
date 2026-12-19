//! The description of an activated ability is what a player reads in the
//! list of actions and on the stack, so it has no name from the code.

use super::activate::ability_description;
use super::effect_label::effect_sentence;
use crate::cards::{registry_cards, tokens};
use crate::game::ability::{all_activated, AbilityEffect, ActivatedAbility};
use crate::game::card::CardDefinition;
use crate::game::zone::ZoneType;

const ZONES: [ZoneType; 5] = [
    ZoneType::Battlefield,
    ZoneType::Hand,
    ZoneType::Graveyard,
    ZoneType::Exile,
    ZoneType::Command,
];

/// CR 111.10: the predefined tokens that the registered cards create.
const TOKENS: [&str; 11] = [
    "Goblin",
    "Treasure",
    "Cat Warrior",
    "Cat",
    "Officer",
    "Elemental",
    "Illusion",
    "Warrior",
    "Eldrazi Spawn",
    "Clue",
    "Food",
];

/// CR 701.34a: a keyword action whose whole text is its name.
const KEYWORD_ACTIONS: [&str; 1] = ["Proliferate"];

const EFFECT_SEPARATOR: &str = ": ";
const DEBUG_MARKS: [&str; 5] = ["(s)", "Some(", " { ", "(\"", "::"];

/// Every registered card, the back face of each double-faced card, and
/// every predefined token.
fn definitions() -> Vec<CardDefinition> {
    let mut definitions = vec![];
    for card in registry_cards() {
        definitions.push(card.clone());
        definitions.extend(card.back_face.as_deref().cloned());
    }
    for name in TOKENS {
        let token = tokens::by_name(name).unwrap_or_else(|| panic!("no token named {name}"));
        definitions.push(CardDefinition::from(token));
    }
    definitions
}

/// Every activated ability of every definition, with the name of its card.
fn abilities() -> Vec<(String, ActivatedAbility)> {
    let mut abilities = vec![];
    for definition in definitions() {
        for zone in ZONES {
            for ability in all_activated(&definition, zone) {
                abilities.push((definition.name.clone(), ability));
            }
        }
    }
    abilities
}

/// "SearchLibrary" and "PtModifier" join two words with no space.
fn has_joined_words(text: &str) -> bool {
    text.chars()
        .zip(text.chars().skip(1))
        .any(|(first, second)| first.is_lowercase() && second.is_uppercase())
}

/// The description of an ability of the card, or of the face, with this
/// name on the battlefield.
fn description_of(name: &str, ability_index: usize) -> String {
    let definition = definitions()
        .into_iter()
        .find(|definition| definition.name == name)
        .unwrap_or_else(|| panic!("no card or face named {name}"));
    let ability = all_activated(&definition, ZoneType::Battlefield)
        .into_iter()
        .nth(ability_index)
        .unwrap_or_else(|| panic!("{name} has no ability {ability_index}"));
    ability_description(&ability)
}

#[test]
fn every_effect_of_an_activated_ability_in_the_registry_has_a_sentence() {
    let without: Vec<String> = abilities()
        .into_iter()
        .filter_map(|(card, ability)| match &ability.effect {
            AbilityEffect::Effect(effect) if effect_sentence(effect).is_none() => {
                Some(format!("{card}: {}", effect.name()))
            }
            _ => None,
        })
        .collect();

    assert_eq!(without, Vec::<String>::new());
}

#[test]
fn no_ability_description_in_the_registry_shows_a_name_from_the_code() {
    let abilities = abilities();
    assert!(!abilities.is_empty());

    let raw: Vec<String> = abilities
        .into_iter()
        .filter_map(|(card, ability)| {
            let description = ability_description(&ability);
            let effect_text = description
                .rsplit(EFFECT_SEPARATOR)
                .next()
                .unwrap_or_default();
            let is_effect_name = match &ability.effect {
                AbilityEffect::Effect(effect) => {
                    effect_text == effect.name() && !KEYWORD_ACTIONS.contains(&effect_text)
                }
                _ => false,
            };
            let is_raw = is_effect_name
                || has_joined_words(&description)
                || DEBUG_MARKS.iter().any(|mark| description.contains(mark));
            is_raw.then(|| format!("{card}: {description}"))
        })
        .collect();

    assert_eq!(raw, Vec::<String>::new());
}

#[test]
fn the_check_for_names_from_the_code_finds_them() {
    assert!(has_joined_words("Sacrifice a creature: DealDamage"));
    assert!(has_joined_words("Remove 1 PowerToughness(PtModifier"));
    assert!(!has_joined_words("{T}, Pay 1 life: Search your library"));
}

#[test]
fn yawgmoth_says_what_its_first_ability_does() {
    assert_eq!(
        description_of("Yawgmoth, Thran Physician", 0),
        "Pay 1 life, Sacrifice another creature: Put a -1/-1 counter on up to one target creature, then draw a card"
    );
}

#[test]
fn toolbox_abilities_keep_their_restrictions_and_token() {
    assert_eq!(
        description_of("Haywire Mite", 0),
        "{G}, Sacrifice this permanent: Exile target noncreature artifact or noncreature enchantment"
    );
    assert_eq!(
        description_of("Grist, the Hunger Tide", 0),
        "+1: Create a 1/1 black and green Insect creature token, then mill a card"
    );
    assert_eq!(
        description_of("Grist, the Hunger Tide", 1),
        "-2: You may sacrifice a creature. When you do, destroy target creature or planeswalker"
    );
}

#[test]
fn hanweir_battlements_describes_its_meld_ability() {
    assert_eq!(
        description_of("Hanweir Battlements", 2),
        "{3}{R}{R}, {T}: If you control this land and a creature named Hanweir Garrison, exile them, then meld them into Hanweir, the Writhing Township"
    );
}

#[test]
fn goblin_bombardment_says_how_much_damage_it_deals() {
    assert_eq!(
        description_of("Goblin Bombardment", 0),
        "Sacrifice a creature: Deal 1 damage to any target"
    );
}

#[test]
fn a_fetch_land_says_what_it_searches_for() {
    assert_eq!(
        description_of("Verdant Catacombs", 0),
        "{T}, Pay 1 life, Sacrifice this permanent: Search your library for a Swamp or Forest card, put it onto the battlefield, then shuffle"
    );
}

// CR 606.4: a loyalty ability with no change in loyalty costs "0".
#[test]
fn the_zero_loyalty_ability_of_ajani_says_what_it_does() {
    assert_eq!(
        description_of("Ajani, Nacatl Avenger", 1),
        "0: Create a 2/1 white Cat Warrior creature token. When you do, if you control a red permanent other than Ajani, he deals damage equal to the number of creatures you control to any target"
    );
}
