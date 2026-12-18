use std::collections::BTreeMap;

use super::builders::{on_battlefield, subtypes};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::CardType;
use crate::game::effect::{Effect, PlayerSpec, TokenDefinition, Value};
use crate::game::mana::{Color, ManaCost, ManaProduction, ManaSymbol, ManaType};

const FOOD_MANA: u32 = 2;
const FOOD_LIFE: u32 = 3;

/// CR 111.10a
pub(crate) fn treasure() -> TokenDefinition {
    TokenDefinition {
        name: "Treasure".into(),
        card_types: vec![CardType::Artifact],
        subtypes: subtypes(&["Treasure"]),
        colors: vec![],
        power: None,
        toughness: None,
        keywords: BTreeMap::new(),
        abilities: Abilities {
            activated: on_battlefield(ActivatedAbility::mana_of_any_color(&[
                AbilityCost::TapSelf,
                AbilityCost::SacrificeSelf,
            ])),
            ..Default::default()
        },
    }
}

/// CR 111.4: a 2/1 white Cat Warrior creature token.
pub(crate) fn cat_warrior() -> TokenDefinition {
    creature_token("Cat Warrior", &["Cat", "Warrior"], Color::White, 2, 1)
}

pub(crate) fn cat() -> TokenDefinition {
    creature_token("Cat", &["Cat"], Color::White, 1, 1)
}

pub(crate) fn officer() -> TokenDefinition {
    creature_token("Officer", &["Officer"], Color::Red, 1, 1)
}

/// CR 111.4: a 1/1 blue Illusion creature token.
pub(crate) fn illusion() -> TokenDefinition {
    creature_token("Illusion", &["Illusion"], Color::Blue, 1, 1)
}

pub(crate) fn elemental() -> TokenDefinition {
    creature_token("Elemental", &["Elemental"], Color::Red, 1, 1)
}

pub(crate) fn goblin() -> TokenDefinition {
    TokenDefinition {
        name: "Goblin".into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Goblin"]),
        colors: vec![Color::Red],
        power: Some(1),
        toughness: Some(1),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

pub(crate) fn warrior() -> TokenDefinition {
    creature_token("Warrior", &["Warrior"], Color::Red, 1, 1)
}

/// CR 111.10f: a Clue, which its controller can sacrifice with {2} to draw
/// a card.
pub(crate) fn clue() -> TokenDefinition {
    TokenDefinition {
        name: "Clue".into(),
        card_types: vec![CardType::Artifact],
        subtypes: subtypes(&["Clue"]),
        colors: vec![],
        power: None,
        toughness: None,
        keywords: BTreeMap::new(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::on_stack(
                vec![
                    AbilityCost::Mana(ManaCost {
                        symbols: vec![ManaSymbol::Generic(2)],
                    }),
                    AbilityCost::SacrificeSelf,
                ],
                Effect::DrawCards {
                    count: Value::Constant(1),
                    player: PlayerSpec::Controller,
                },
            )]),
            ..Default::default()
        },
    }
}

/// CR 111.10b: "{2}, {T}, Sacrifice this token: You gain 3 life."
pub(crate) fn food() -> TokenDefinition {
    TokenDefinition {
        name: "Food".into(),
        card_types: vec![CardType::Artifact],
        subtypes: subtypes(&["Food"]),
        colors: vec![],
        power: None,
        toughness: None,
        keywords: BTreeMap::new(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::on_stack(
                vec![
                    AbilityCost::Mana(ManaCost {
                        symbols: vec![ManaSymbol::Generic(FOOD_MANA)],
                    }),
                    AbilityCost::TapSelf,
                    AbilityCost::SacrificeSelf,
                ],
                Effect::GainLife {
                    amount: Value::Constant(FOOD_LIFE),
                    player: PlayerSpec::Controller,
                },
            )]),
            ..Default::default()
        },
    }
}

/// CR 701.47a: a 0/0 black [subtype] Army creature token.
pub(crate) fn army(subtype: &str) -> TokenDefinition {
    let mut token = creature_token(
        &format!("{subtype} Army"),
        &[subtype, "Army"],
        Color::Black,
        0,
        0,
    );
    token.name = format!("{subtype} Army");
    token
}

/// The Eldrazi Spawn token from CR 111.10? It has the sacrifice mana
/// ability printed in the deck list.
pub(crate) fn eldrazi_spawn() -> TokenDefinition {
    let mut token = creature_token("Eldrazi Spawn", &["Eldrazi", "Spawn"], Color::Black, 0, 1);
    token.colors = vec![];
    token.abilities = Abilities {
        activated: on_battlefield(vec![ActivatedAbility::mana(
            vec![AbilityCost::SacrificeSelf],
            vec![ManaProduction::new(ManaType::Colorless, 1)],
        )]),
        ..Default::default()
    };
    token
}

pub(crate) fn eldrazi_scion() -> TokenDefinition {
    let mut token = eldrazi_spawn();
    token.name = "Eldrazi Scion".into();
    token.subtypes = subtypes(&["Eldrazi", "Scion"]);
    token.power = Some(1);
    token.toughness = Some(1);
    token
}

fn creature_token(
    name: &str,
    creature_types: &[&str],
    color: Color,
    power: i32,
    toughness: i32,
) -> TokenDefinition {
    TokenDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(creature_types),
        colors: vec![color],
        power: Some(power),
        toughness: Some(toughness),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

/// CR 111.10: the predefined tokens, by name.
pub(crate) fn by_name(name: &str) -> Option<TokenDefinition> {
    let token = match name {
        "Goblin" => goblin(),
        "Treasure" => treasure(),
        "Cat Warrior" => cat_warrior(),
        "Cat" => cat(),
        "Officer" => officer(),
        "Elemental" => elemental(),
        "Illusion" => illusion(),
        "Warrior" => warrior(),
        "Eldrazi Spawn" => eldrazi_spawn(),
        "Clue" => clue(),
        "Food" => food(),
        _ => return None,
    };
    Some(token)
}
