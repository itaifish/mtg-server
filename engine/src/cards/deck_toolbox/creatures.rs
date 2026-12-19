use std::collections::{BTreeMap, HashMap};

use super::super::builders::{
    card_type, chosen, cost, enters, filter, not, on_battlefield, restricted, triggered, vanilla,
    B, FIRST_TARGET, G, M1, M2, W,
};
use super::super::tokens;
use super::texts::{
    CARRION_FEEDER_ID, CARRION_FEEDER_TEXT, CAULDRON_FAMILIAR_ID, CAULDRON_FAMILIAR_TEXT,
    DELIGHTED_HALFLING_ID, DELIGHTED_HALFLING_TEXT, GILDED_GOOSE_ID, GILDED_GOOSE_TEXT,
    HAYWIRE_MITE_ID, HAYWIRE_MITE_TEXT, SAMWISE_ID, SAMWISE_TEXT, YAWGMOTH_ID, YAWGMOTH_TEXT,
    YOUNG_WOLF_ID, YOUNG_WOLF_TEXT,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{
    ControllerFilter, Effect, Filter, PlayerSpec, TargetKind, TargetSpec, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaProduction, ManaRestriction, ManaType};
use crate::game::state::SAGA_SUBTYPE;
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const FOOD: &str = "Food";
const HUMANS: &str = "Humans";
const MITE_LIFE: u32 = 2;
const SAMWISE_FOODS: u32 = 3;
const YAWGMOTH_LIFE: u32 = 1;
/// CR 105.1
const COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];
const FAMILIAR_ENTERS: &str =
    "When this creature enters, each opponent loses 1 life and you gain 1 life.";
const GOOSE_ENTERS: &str = "When this creature enters, create a Food token.";
const MITE_DIES: &str = "When this creature dies, you gain 2 life.";
const SAMWISE_TRIGGER: &str =
    "Whenever another nontoken creature you control enters, create a Food token.";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        carrion_feeder(),
        cauldron_familiar(),
        delighted_halfling(),
        gilded_goose(),
        haywire_mite(),
        samwise_gamgee(),
        yawgmoth(),
        young_wolf(),
    ]
}

fn create_food() -> Effect {
    Effect::CreateToken {
        token: TokenSource::Defined(Box::new(tokens::food())),
        count: Value::Constant(ONE),
        player: PlayerSpec::Controller,
    }
}

fn sacrifice_foods(count: u32) -> AbilityCost {
    AbilityCost::Sacrifice {
        count,
        filters: vec![Filter::HasSubtype(FOOD.into())],
    }
}

fn carrion_feeder() -> CardDefinition {
    let grow = ActivatedAbility::on_stack(
        vec![AbilityCost::Sacrifice {
            count: ONE,
            filters: vec![card_type(CardType::Creature)],
        }],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: Value::Constant(ONE),
        },
    );
    CardDefinition {
        rules_text: CARRION_FEEDER_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::CantBlock, ONE)]),
        abilities: Abilities {
            activated: on_battlefield(vec![grow]),
            ..Default::default()
        },
        ..vanilla(
            "Carrion Feeder",
            CARRION_FEEDER_ID,
            cost(&[B]),
            &[Color::Black],
            1,
            1,
            &["Zombie"],
        )
    }
}

/// CR 113.6: the second ability functions while the card is in its owner's
/// graveyard.
fn cauldron_familiar() -> CardDefinition {
    let drain = enters(
        Effect::Sequence(vec![
            Effect::LoseLife {
                amount: Value::Constant(ONE),
                player: PlayerSpec::Opponent,
            },
            Effect::GainLife {
                amount: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ]),
        FAMILIAR_ENTERS,
    );
    let come_back = ActivatedAbility::on_stack(
        vec![sacrifice_foods(ONE)],
        ToolboxEffect::ReturnSourceFromGraveyard {
            counter: None,
            epoch: None,
        }
        .into(),
    );
    CardDefinition {
        rules_text: CAULDRON_FAMILIAR_TEXT.into(),
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Graveyard, vec![come_back])]),
            triggered: on_battlefield(vec![drain]),
            ..Default::default()
        },
        ..vanilla(
            "Cauldron Familiar",
            CAULDRON_FAMILIAR_ID,
            cost(&[B]),
            &[Color::Black],
            1,
            1,
            &["Cat"],
        )
    }
}

/// CR 106.6: the mana of the second ability can pay only for a legendary
/// spell, and that spell can't be countered.
fn delighted_halfling() -> CardDefinition {
    let mut abilities = vec![ActivatedAbility::tap_for(ManaType::Colorless)];
    abilities.extend(COLORS.iter().map(|color| {
        ActivatedAbility::mana(
            vec![AbilityCost::TapSelf],
            vec![ManaProduction {
                mana_type: ManaType::from(*color),
                amount: ONE,
                restriction: Some(ManaRestriction::LegendarySpell),
            }],
        )
    }));
    CardDefinition {
        rules_text: DELIGHTED_HALFLING_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(abilities),
            ..Default::default()
        },
        ..vanilla(
            "Delighted Halfling",
            DELIGHTED_HALFLING_ID,
            cost(&[G]),
            &[Color::Green],
            1,
            2,
            &["Halfling", "Citizen"],
        )
    }
}

fn gilded_goose() -> CardDefinition {
    let lay = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1, G])), AbilityCost::TapSelf],
        create_food(),
    );
    let mut abilities = vec![lay];
    abilities.extend(ActivatedAbility::mana_of_any_color(&[
        AbilityCost::TapSelf,
        sacrifice_foods(ONE),
    ]));
    CardDefinition {
        rules_text: GILDED_GOOSE_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flying, ONE)]),
        abilities: Abilities {
            activated: on_battlefield(abilities),
            triggered: on_battlefield(vec![enters(create_food(), GOOSE_ENTERS)]),
            ..Default::default()
        },
        ..vanilla(
            "Gilded Goose",
            GILDED_GOOSE_ID,
            cost(&[G]),
            &[Color::Green],
            0,
            2,
            &["Bird"],
        )
    }
}

fn haywire_mite() -> CardDefinition {
    let gain = triggered(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        vec![TriggerFilter::IsSelf],
        Effect::GainLife {
            amount: Value::Constant(MITE_LIFE),
            player: PlayerSpec::Controller,
        },
        MITE_DIES,
    );
    let noncreature = |kind: TargetKind| {
        restricted(
            kind,
            ControllerFilter::Any,
            vec![not(card_type(CardType::Creature))],
        )
    };
    let exile = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[G])), AbilityCost::SacrificeSelf],
        Effect::Exile {
            target: chosen(
                FIRST_TARGET,
                vec![
                    noncreature(TargetKind::Artifact),
                    noncreature(TargetKind::Enchantment),
                ],
            ),
        },
    );
    CardDefinition {
        card_types: vec![CardType::Artifact, CardType::Creature],
        rules_text: HAYWIRE_MITE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![exile]),
            triggered: on_battlefield(vec![gain]),
            ..Default::default()
        },
        ..vanilla(
            "Haywire Mite",
            HAYWIRE_MITE_ID,
            cost(&[M1]),
            &[],
            1,
            1,
            &["Insect"],
        )
    }
}

/// CR 700.6: an object is historic if it is legendary, an artifact, or a
/// Saga.
fn historic() -> Filter {
    filter(ExtendedFilter::AnyOf(vec![
        card_type(CardType::Artifact),
        filter(ExtendedFilter::Supertype(Supertype::Legendary)),
        Filter::HasSubtype(SAGA_SUBTYPE.into()),
    ]))
}

fn samwise_gamgee() -> CardDefinition {
    let food = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![
            TriggerFilter::ObjectMatches(vec![
                card_type(CardType::Creature),
                not(filter(ExtendedFilter::Token)),
            ]),
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::Not(Box::new(TriggerFilter::IsSelf)),
        ],
        create_food(),
        SAMWISE_TRIGGER,
    );
    let historic_card_in_your_graveyard = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![historic()],
    );
    let regrow = ActivatedAbility::on_stack(
        vec![sacrifice_foods(SAMWISE_FOODS)],
        Effect::Bounce {
            target: chosen(FIRST_TARGET, vec![historic_card_in_your_graveyard]),
        },
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: SAMWISE_TEXT.into(),
        abilities: Abilities {
            activated: on_battlefield(vec![regrow]),
            triggered: on_battlefield(vec![food]),
            ..Default::default()
        },
        ..vanilla(
            "Samwise Gamgee",
            SAMWISE_ID,
            cost(&[G, W]),
            &[Color::Green, Color::White],
            2,
            2,
            &["Halfling", "Peasant"],
        )
    }
}

/// CR 702.16a: protection from a creature type names the plural of the
/// type.
fn yawgmoth() -> CardDefinition {
    let weaken = ActivatedAbility::on_stack(
        vec![
            AbilityCost::PayLife(YAWGMOTH_LIFE),
            AbilityCost::Sacrifice {
                count: ONE,
                filters: vec![
                    card_type(CardType::Creature),
                    filter(ExtendedFilter::OtherThanSource),
                ],
            },
        ],
        Effect::Sequence(vec![
            Effect::AddCounters {
                target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
                counter: CounterType::minus_one_minus_one(),
                count: Value::Constant(ONE),
            },
            Effect::DrawCards {
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            },
        ]),
    )
    .optional_target();
    let proliferate = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[B, B])), AbilityCost::Discard(ONE)],
        ToolboxEffect::Proliferate.into(),
    );
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: YAWGMOTH_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Protection(HUMANS.into()), ONE)]),
        abilities: Abilities {
            activated: on_battlefield(vec![weaken, proliferate]),
            ..Default::default()
        },
        ..vanilla(
            "Yawgmoth, Thran Physician",
            YAWGMOTH_ID,
            cost(&[M2, B, B]),
            &[Color::Black],
            2,
            4,
            &["Human", "Cleric"],
        )
    }
}

fn young_wolf() -> CardDefinition {
    CardDefinition {
        rules_text: YOUNG_WOLF_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Undying, ONE)]),
        ..vanilla(
            "Young Wolf",
            YOUNG_WOLF_ID,
            cost(&[G]),
            &[Color::Green],
            1,
            1,
            &["Wolf"],
        )
    }
}
