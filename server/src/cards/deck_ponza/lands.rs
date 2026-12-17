use std::collections::BTreeMap;

use super::super::builders::{
    cost, filter, not, on_battlefield, restricted, subtypes, FIRST_TARGET, M2, M3, R, W,
};
use super::spells::basic_land_search;
use super::texts::{
    CASTLE_ARDENVALE_ID, CASTLE_ARDENVALE_TEXT, CORI_MOUNTAIN_MONASTERY_ID,
    CORI_MOUNTAIN_MONASTERY_TEXT, DEMOLITION_FIELD_ID, DEMOLITION_FIELD_TEXT, FIELD_OF_RUIN_ID,
    FIELD_OF_RUIN_TEXT, SUNKEN_CITADEL_ID, SUNKEN_CITADEL_TEXT,
};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, COLORS, ISLAND, PLAINS,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect, ExtendedFilter};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec,
    TokenDefinition, TokenSource, Value,
};
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaProduction, ManaRestriction, ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

const ONE: u32 = 1;
const HUMAN_POWER: i32 = 1;
const HUMAN_TOUGHNESS: i32 = 1;
const CITADEL_LAND_MANA: u32 = 2;
const CAVE: &str = "Cave";
const UNTAPPED: bool = false;
const DEMOLITION_SEARCH: &str =
    "Search your library for a basic land card, put it onto the battlefield, then shuffle";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        castle_ardenvale(),
        cori_mountain_monastery(),
        sunken_citadel(),
        field_of_ruin(),
        demolition_field(),
    ]
}

fn land(name: &str, oracle_id: &str, text: &str, abilities: Abilities) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        card_types: vec![CardType::Land],
        rules_text: text.into(),
        abilities,
        ..Default::default()
    }
}

/// CR 614.1c: a replacement effect on how this land enters.
fn as_enters(modification: EventModification) -> StaticAbility {
    StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        modification,
        is_self_replacement: true,
    }
}

fn you_control(filters: Vec<Filter>) -> Condition {
    Condition::ControlPermanent(Selector::Permanents {
        controller: ControllerFilter::You,
        filters,
    })
}

fn tap_and_pay(mana: &[ManaSymbol]) -> Vec<AbilityCost> {
    vec![AbilityCost::Mana(cost(mana)), AbilityCost::TapSelf]
}

/// CR 111.4: a 1/1 white Human creature token.
fn human() -> TokenDefinition {
    TokenDefinition {
        name: "Human".into(),
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Human"]),
        colors: vec![Color::White],
        power: Some(HUMAN_POWER),
        toughness: Some(HUMAN_TOUGHNESS),
        keywords: BTreeMap::new(),
        abilities: Abilities::default(),
    }
}

fn castle_ardenvale() -> CardDefinition {
    let recruit = ActivatedAbility::on_stack(
        tap_and_pay(&[M2, W, W]),
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(human())),
            count: Value::Constant(ONE),
            player: PlayerSpec::Controller,
        },
    );
    land(
        "Castle Ardenvale",
        CASTLE_ARDENVALE_ID,
        CASTLE_ARDENVALE_TEXT,
        Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::White), recruit]),
            static_abilities: on_battlefield(vec![as_enters(
                EventModification::EntersTappedUnless(you_control(vec![Filter::HasSubtype(
                    PLAINS.into(),
                )])),
            )]),
            ..Default::default()
        },
    )
}

fn cori_mountain_monastery() -> CardDefinition {
    let plains_or_island = filter(ExtendedFilter::AnyOf(vec![
        Filter::HasSubtype(PLAINS.into()),
        Filter::HasSubtype(ISLAND.into()),
    ]));
    let impulse = ActivatedAbility::on_stack(
        tap_and_pay(&[M3, R]),
        ComboEffect::ImpulseDraw { count: ONE }.into(),
    );
    land(
        "Cori Mountain Monastery",
        CORI_MOUNTAIN_MONASTERY_ID,
        CORI_MOUNTAIN_MONASTERY_TEXT,
        Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Red), impulse]),
            static_abilities: on_battlefield(vec![as_enters(
                EventModification::EntersTappedUnless(you_control(vec![plains_or_island])),
            )]),
            ..Default::default()
        },
    )
}

/// CR 105.4, 106.6: each color has the two mana abilities, and only the
/// ones of the chosen color can be activated.
fn sunken_citadel() -> CardDefinition {
    let chose = |color: Color| Condition::Extended(ExtendedCondition::SourceChoseColor(color));
    let one = COLORS
        .iter()
        .map(|color| ActivatedAbility::tap_for(ManaType::from(*color)).only_if(chose(*color)));
    let two = COLORS.iter().map(|color| {
        let produced = ManaProduction {
            mana_type: ManaType::from(*color),
            amount: CITADEL_LAND_MANA,
            restriction: Some(ManaRestriction::LandAbility),
        };
        ActivatedAbility::mana(vec![AbilityCost::TapSelf], vec![produced]).only_if(chose(*color))
    });
    CardDefinition {
        subtypes: subtypes(&[CAVE]),
        ..land(
            "Sunken Citadel",
            SUNKEN_CITADEL_ID,
            SUNKEN_CITADEL_TEXT,
            Abilities {
                activated: on_battlefield(one.chain(two).collect()),
                static_abilities: on_battlefield(vec![
                    as_enters(EventModification::EntersTapped),
                    as_enters(EventModification::ChooseColor),
                ]),
                ..Default::default()
            },
        )
    }
}

fn nonbasic_land_of_an_opponent() -> TargetSpec {
    let nonbasic = not(filter(ExtendedFilter::Supertype(Supertype::Basic)));
    TargetSpec::Chosen {
        index: FIRST_TARGET,
        valid_kinds: vec![restricted(
            TargetKind::Land,
            ControllerFilter::Opponent,
            vec![nonbasic],
        )],
    }
}

/// "{T}: Add {C}." and "{2}, {T}, Sacrifice this land: Destroy target
/// nonbasic land an opponent controls." The controller of that land does
/// `their_search`, then the controller of the ability does `your_search`.
fn land_destroying_land(
    name: &str,
    oracle_id: &str,
    text: &str,
    their_search: Effect,
    your_search: Effect,
) -> CardDefinition {
    let target = nonbasic_land_of_an_opponent();
    let destroy = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M2])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::Sequence(vec![
            ControlEffect::ForTargetController {
                target: target.clone(),
                first: Box::new(Effect::Destroy { target }),
                then: Box::new(their_search),
                power_as_x: false,
            }
            .into(),
            your_search,
        ]),
    );
    land(
        name,
        oracle_id,
        text,
        Abilities {
            activated: on_battlefield(vec![
                ActivatedAbility::tap_for(ManaType::Colorless),
                destroy,
            ]),
            ..Default::default()
        },
    )
}

/// CR 701.23b: a player who searches for a basic land card may find none.
fn field_of_ruin() -> CardDefinition {
    land_destroying_land(
        "Field of Ruin",
        FIELD_OF_RUIN_ID,
        FIELD_OF_RUIN_TEXT,
        basic_land_search(UNTAPPED),
        basic_land_search(UNTAPPED),
    )
}

fn demolition_field() -> CardDefinition {
    let may_search = || -> Effect {
        ExtendedEffect::May {
            effect: basic_land_search(UNTAPPED),
            description: DEMOLITION_SEARCH.into(),
        }
        .into()
    };
    land_destroying_land(
        "Demolition Field",
        DEMOLITION_FIELD_ID,
        DEMOLITION_FIELD_TEXT,
        may_search(),
        may_search(),
    )
}
