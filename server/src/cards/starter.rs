use super::builders::{
    cost, instant, mana_dork, sorcery, vanilla, B, FIRST_TARGET, G, M1, M2, M3, M4, R, U, W,
};
use crate::game::card::CardDefinition;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::mana::{Color, ManaType};

pub(super) fn cards() -> Vec<CardDefinition> {
    [
        mana_creatures(),
        vanilla_creatures(),
        instants(),
        sorceries(),
    ]
    .concat()
}

fn mana_creatures() -> Vec<CardDefinition> {
    vec![
        mana_dork(
            "Llanowar Elves",
            "68954295-54e3-4303-a6bc-fc4547a4e3a3",
            cost(&[G]),
            &[Color::Green],
            &["Elf", "Druid"],
            ManaType::Green,
        ),
        mana_dork(
            "Elvish Mystic",
            "3f3b2c10-21f8-4e13-be83-4ef3fa36e123",
            cost(&[G]),
            &[Color::Green],
            &["Elf", "Druid"],
            ManaType::Green,
        ),
    ]
}

fn vanilla_creatures() -> Vec<CardDefinition> {
    vec![
        vanilla(
            "Savannah Lions",
            "60ba93eb-39e6-4af2-9c66-cd38f72daff2",
            cost(&[W]),
            &[Color::White],
            2,
            1,
            &["Cat"],
        ),
        vanilla(
            "Coral Merfolk",
            "4ed27607-21a8-4bc3-997e-6d2242313f6d",
            cost(&[M1, U]),
            &[Color::Blue],
            2,
            1,
            &["Merfolk"],
        ),
        vanilla(
            "Walking Corpse",
            "fea95888-e16a-4209-9cd4-623f7f4d2f67",
            cost(&[M1, B]),
            &[Color::Black],
            2,
            2,
            &["Zombie"],
        ),
        vanilla(
            "Goblin Piker",
            "50608184-90d3-43d2-a221-deb186c78323",
            cost(&[M1, R]),
            &[Color::Red],
            2,
            1,
            &["Goblin", "Warrior"],
        ),
        vanilla(
            "Grizzly Bears",
            "14c8f55d-d177-4c25-a931-ebeb9e6062a0",
            cost(&[M1, G]),
            &[Color::Green],
            2,
            2,
            &["Bear"],
        ),
        vanilla(
            "Runeclaw Bear",
            "ec49dfcf-d16d-4621-af4b-4a6f09043221",
            cost(&[M1, G]),
            &[Color::Green],
            2,
            2,
            &["Bear"],
        ),
        vanilla(
            "Gray Ogre",
            "83c8a3a6-2e1a-4e26-8847-6d066f42d906",
            cost(&[M2, R]),
            &[Color::Red],
            2,
            2,
            &["Ogre"],
        ),
        vanilla(
            "Centaur Courser",
            "2f5bf099-2e01-4e1c-9ebf-0ce0ac66939e",
            cost(&[M2, G]),
            &[Color::Green],
            3,
            3,
            &["Centaur", "Warrior"],
        ),
        vanilla(
            "Hill Giant",
            "342199e0-15b6-4824-83da-25caef2592b3",
            cost(&[M3, R]),
            &[Color::Red],
            3,
            3,
            &["Giant"],
        ),
        vanilla(
            "Siege Mastodon",
            "b4c404d8-9f2d-4429-ac36-449ae319abb7",
            cost(&[M4, W]),
            &[Color::White],
            3,
            5,
            &["Elephant"],
        ),
        vanilla(
            "Craw Wurm",
            "6a462a69-3e42-41de-a3aa-a488d9f38d69",
            cost(&[M4, G, G]),
            &[Color::Green],
            6,
            4,
            &["Wurm"],
        ),
    ]
}

fn instants() -> Vec<CardDefinition> {
    vec![
        instant(
            "Lightning Bolt",
            "4457ed35-7c10-48c8-9776-456485fdf070",
            cost(&[R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(3),
                target: TargetSpec::Chosen {
                    index: FIRST_TARGET,
                    valid_kinds: vec![
                        TargetKind::Player,
                        TargetKind::Creature,
                        TargetKind::Planeswalker,
                    ],
                },
            },
        ),
        instant(
            "Healing Salve",
            "8da8644c-75a1-4fe9-8e94-900d948d631c",
            cost(&[W]),
            &[Color::White],
            Effect::GainLife {
                amount: Value::Constant(3),
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            },
        ),
    ]
}

fn sorceries() -> Vec<CardDefinition> {
    vec![
        sorcery(
            "Divination",
            "273b339c-964b-4a18-8eb5-ceb8abcdfd9e",
            cost(&[M2, U]),
            &[Color::Blue],
            Effect::DrawCards {
                count: Value::Constant(2),
                player: PlayerSpec::Controller,
            },
        ),
        sorcery(
            "Mind Rot",
            "833a8604-92d5-443b-9bc0-bd91c973ef07",
            cost(&[M2, B]),
            &[Color::Black],
            Effect::Discard {
                count: Value::Constant(2),
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            },
        ),
    ]
}
