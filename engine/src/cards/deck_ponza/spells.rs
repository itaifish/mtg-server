use super::super::builders::instant;
use super::super::builders::{
    chosen, cost, restricted, sorcery, subtypes, FIRST_TARGET, M1, M2, M3, R, W,
};
use super::texts::{
    AVENGERS_DISASSEMBLED_ID, AVENGERS_DISASSEMBLED_TEXT, CLEANSING_WILDFIRE_ID,
    CLEANSING_WILDFIRE_TEXT, MADCAP_EXPERIMENT_ID, MADCAP_EXPERIMENT_TEXT, PATH_TO_EXILE_ID,
    PATH_TO_EXILE_TEXT, PRICE_OF_FREEDOM_ID, PRICE_OF_FREEDOM_TEXT, WRATH_OF_GOD_ID,
    WRATH_OF_GOD_TEXT,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{CastingRules, Mode, ModeEffect, Modes};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::{
    ControllerFilter, Effect, LibraryFilter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const TAPPED: bool = true;
const AVENGERS_DAMAGE: u32 = 3;
const AVENGERS_FEWEST_MODES: u32 = 1;
const AVENGERS_MOST_MODES: u32 = 2;
const AVENGERS_DAMAGE_MODE: &str = "Avengers Disassembled deals 3 damage to each creature.";
const AVENGERS_LAND_MODE: &str = "Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.";
const LESSON: &str = "Lesson";
const TAPPED_SEARCH: &str =
    "Search your library for a basic land card, put it onto the battlefield tapped, then shuffle";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        avengers_disassembled(),
        cleansing_wildfire(),
        price_of_freedom(),
        path_to_exile(),
        madcap_experiment(),
        wrath_of_god(),
    ]
}

/// "Search your library for a basic land card, put it onto the
/// battlefield, then shuffle."
pub(super) fn basic_land_search(tapped: bool) -> Effect {
    Effect::SearchLibrary {
        filter: LibraryFilter {
            card_types: vec![CardType::Land],
            basic: true,
            ..Default::default()
        },
        destination: ZoneType::Battlefield,
        count: ONE,
        reveal: false,
        tapped,
        shuffle: true,
    }
}

fn every_creature() -> TargetSpec {
    TargetSpec::Each(Selector::Creatures {
        controller: ControllerFilter::Any,
        filters: vec![],
    })
}

/// "[act on the target]. Its controller may search their library for a
/// basic land card, put it onto the battlefield tapped, then shuffle."
fn then_its_controller_may_search(kinds: Vec<TargetKind>, act: fn(TargetSpec) -> Effect) -> Effect {
    let target = chosen(FIRST_TARGET, kinds);
    ControlEffect::ForTargetController {
        target: target.clone(),
        first: Box::new(act(target)),
        then: Box::new(
            ExtendedEffect::May {
                effect: basic_land_search(TAPPED),
                description: TAPPED_SEARCH.into(),
            }
            .into(),
        ),
        power_as_x: false,
    }
    .into()
}

fn destroy(target: TargetSpec) -> Effect {
    Effect::Destroy { target }
}

fn exile(target: TargetSpec) -> Effect {
    Effect::Exile { target }
}

fn draw_a_card() -> Effect {
    Effect::DrawCards {
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    }
}

/// CR 700.2: "Choose one or both".
fn avengers_disassembled() -> CardDefinition {
    let damage = Mode {
        label: AVENGERS_DAMAGE_MODE.into(),
        effect: ModeEffect::Fixed(Effect::DealDamage {
            amount: Value::Constant(AVENGERS_DAMAGE),
            target: every_creature(),
        }),
    };
    let land = Mode {
        label: AVENGERS_LAND_MODE.into(),
        effect: ModeEffect::Fixed(then_its_controller_may_search(
            vec![TargetKind::Land],
            destroy,
        )),
    };
    CardDefinition {
        name: "Avengers Disassembled".into(),
        oracle_id: AVENGERS_DISASSEMBLED_ID.into(),
        mana_cost: Some(cost(&[M1, R, R])),
        colors: vec![Color::Red],
        card_types: vec![CardType::Sorcery],
        rules_text: AVENGERS_DISASSEMBLED_TEXT.into(),
        casting: CastingRules {
            modes: Some(Modes {
                min: AVENGERS_FEWEST_MODES,
                max: AVENGERS_MOST_MODES,
                options: vec![damage, land],
            }),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn cleansing_wildfire() -> CardDefinition {
    CardDefinition {
        rules_text: CLEANSING_WILDFIRE_TEXT.into(),
        ..sorcery(
            "Cleansing Wildfire",
            CLEANSING_WILDFIRE_ID,
            cost(&[M1, R]),
            &[Color::Red],
            Effect::Sequence(vec![
                then_its_controller_may_search(vec![TargetKind::Land], destroy),
                draw_a_card(),
            ]),
        )
    }
}

fn price_of_freedom() -> CardDefinition {
    let of_an_opponent = |kind: TargetKind| restricted(kind, ControllerFilter::Opponent, vec![]);
    CardDefinition {
        subtypes: subtypes(&[LESSON]),
        rules_text: PRICE_OF_FREEDOM_TEXT.into(),
        ..sorcery(
            "Price of Freedom",
            PRICE_OF_FREEDOM_ID,
            cost(&[M1, R]),
            &[Color::Red],
            Effect::Sequence(vec![
                then_its_controller_may_search(
                    vec![
                        of_an_opponent(TargetKind::Artifact),
                        of_an_opponent(TargetKind::Land),
                    ],
                    destroy,
                ),
                draw_a_card(),
            ]),
        )
    }
}

fn path_to_exile() -> CardDefinition {
    CardDefinition {
        rules_text: PATH_TO_EXILE_TEXT.into(),
        ..instant(
            "Path to Exile",
            PATH_TO_EXILE_ID,
            cost(&[W]),
            &[Color::White],
            then_its_controller_may_search(vec![TargetKind::Creature], exile),
        )
    }
}

fn madcap_experiment() -> CardDefinition {
    CardDefinition {
        rules_text: MADCAP_EXPERIMENT_TEXT.into(),
        ..sorcery(
            "Madcap Experiment",
            MADCAP_EXPERIMENT_ID,
            cost(&[M3, R]),
            &[Color::Red],
            PonzaEffect::RevealUntilArtifact.into(),
        )
    }
}

/// CR 701.19c: the creatures can't be regenerated.
fn wrath_of_god() -> CardDefinition {
    CardDefinition {
        rules_text: WRATH_OF_GOD_TEXT.into(),
        ..sorcery(
            "Wrath of God",
            WRATH_OF_GOD_ID,
            cost(&[M2, W, W]),
            &[Color::White],
            PonzaEffect::DestroyWithoutRegeneration {
                target: every_creature(),
            }
            .into(),
        )
    }
}
