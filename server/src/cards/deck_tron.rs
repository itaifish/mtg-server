use super::builders::{
    any_target, artifact, card_type, charge, chosen, colored, cost, enters, enters_with, not,
    on_battlefield, restricted, subtypes, FIRST_TARGET, M1, M2, M8, X,
};
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::{
    AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{ExtendedEffect, ExtendedValue};
use crate::game::effect::{
    ControllerFilter, Effect, LibraryFilter, PlayerSpec, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaSymbol, ManaType};
use crate::game::zone::ZoneType;

mod hate;

use hate::{
    disruptor_flute, ensnaring_bridge, grafdiggers_cage, liquimetal_coating, the_stone_brain,
    tormods_crypt,
};

mod planeswalkers;

use planeswalkers::{karn_the_great_creator, ugin_eye_of_the_storms};

const ONE: Value = Value::Constant(1);
const OIL: &str = "oil";
const STATION_CHARGE: u32 = 5;
const SYLEX_DAMAGE: u32 = 10;
const SYLEX_OIL_COST: u32 = 10;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        expedition_map(),
        karn_the_great_creator(),
        ugin_eye_of_the_storms(),
        mind_stone(),
        walking_ballista(),
        disruptor_flute(),
        the_filigree_sylex(),
        extinguisher_battleship(),
        grafdiggers_cage(),
        sundering_titan(),
        liquimetal_coating(),
        ensnaring_bridge(),
        the_stone_brain(),
        tormods_crypt(),
    ]
}

fn colored_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![colored()],
    )
}

fn noncreature_permanent() -> TargetKind {
    restricted(
        TargetKind::Permanent,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    )
}

fn noncreature_artifact() -> TargetKind {
    restricted(
        TargetKind::Artifact,
        ControllerFilter::Any,
        vec![not(card_type(CardType::Creature))],
    )
}

fn oil() -> CounterType {
    CounterType::Named(OIL.into())
}

fn expedition_map() -> CardDefinition {
    let ability = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[ManaSymbol::Generic(2)])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::SearchLibrary {
            filter: LibraryFilter {
                card_types: vec![CardType::Land],
                ..Default::default()
            },
            destination: ZoneType::Hand,
            count: 1,
            reveal: true,
            tapped: false,
            shuffle: true,
        },
    );
    CardDefinition {
        rules_text: "{2}, {T}, Sacrifice this artifact: Search your library for a land card, reveal it, put it into your hand, then shuffle.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ability]),
            ..Default::default()
        },
        ..artifact(
            "Expedition Map",
            "8fcf50cd-e6d0-4516-850f-d42ee75dcc3a",
            cost(&[M1]),
        )
    }
}

fn mind_stone() -> CardDefinition {
    let draw = ActivatedAbility::on_stack(
        vec![
            AbilityCost::Mana(cost(&[M1])),
            AbilityCost::TapSelf,
            AbilityCost::SacrificeSelf,
        ],
        Effect::DrawCards {
            count: ONE,
            player: PlayerSpec::Controller,
        },
    );
    CardDefinition {
        rules_text: "{T}: Add {C}.\n{1}, {T}, Sacrifice this artifact: Draw a card.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Colorless), draw]),
            ..Default::default()
        },
        ..artifact(
            "Mind Stone",
            "c97361b5-af16-4a7b-af85-a429dbaf4ad2",
            cost(&[M2]),
        )
    }
}

fn walking_ballista() -> CardDefinition {
    let add_counter = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[ManaSymbol::Generic(4)]))],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: CounterType::plus_one_plus_one(),
            count: ONE,
        },
    );
    let ping = ActivatedAbility::on_stack(
        vec![AbilityCost::RemoveCounters {
            counter: CounterType::plus_one_plus_one(),
            count: 1,
        }],
        Effect::DealDamage {
            amount: ONE,
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    CardDefinition {
        rules_text: "This creature enters with X +1/+1 counters on it.\n{4}: Put a +1/+1 counter on this creature.\nRemove a +1/+1 counter from this creature: It deals 1 damage to any target.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![add_counter, ping]),
            static_abilities: on_battlefield(vec![enters_with(
                CounterType::plus_one_plus_one(),
                Value::X,
            )]),
            ..Default::default()
        },
        ..CardDefinition {
            name: "Walking Ballista".into(),
            oracle_id: "4b515bb0-f275-4400-8032-3173b799ab40".into(),
            mana_cost: Some(cost(&[X, X])),
            card_types: vec![CardType::Artifact, CardType::Creature],
            subtypes: subtypes(&["Construct"]),
            power: Some(0),
            toughness: Some(0),
            ..Default::default()
        }
    }
}

fn the_filigree_sylex() -> CardDefinition {
    let add_oil = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: oil(),
            count: ONE,
        },
    );
    let sweep = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { counter: oil() }.into(),
    );
    let blast = ActivatedAbility::on_stack(
        vec![
            AbilityCost::TapSelf,
            AbilityCost::RemoveCountersAmong {
                counter: oil(),
                count: SYLEX_OIL_COST,
            },
            AbilityCost::SacrificeSelf,
        ],
        Effect::DealDamage {
            amount: Value::Constant(SYLEX_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
    );
    CardDefinition {
        rules_text: "{T}: Put an oil counter on The Filigree Sylex.\n{T}, Sacrifice The Filigree Sylex: Destroy each nonland permanent with mana value equal to the number of oil counters on The Filigree Sylex.\n{T}, Remove ten oil counters from among permanents you control and sacrifice The Filigree Sylex: It deals 10 damage to any target.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: on_battlefield(vec![add_oil, sweep, blast]),
            ..Default::default()
        },
        ..artifact(
            "The Filigree Sylex",
            "38347ab3-ae43-4d10-b665-8520ace0eb76",
            cost(&[M2]),
        )
    }
}

fn extinguisher_battleship() -> CardDefinition {
    let enters_trigger = enters(
        Effect::Sequence(vec![
            Effect::Destroy {
                target: chosen(FIRST_TARGET, vec![noncreature_permanent()]),
            },
            Effect::DealDamage {
                amount: Value::Constant(4),
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::Any,
                    filters: vec![],
                }),
            },
        ]),
        "When this Spacecraft enters, destroy target noncreature permanent. Then this Spacecraft deals 4 damage to each creature.",
    );
    let station = ActivatedAbility::on_stack(
        vec![AbilityCost::TapAnotherCreature],
        Effect::AddCounters {
            target: TargetSpec::Source,
            counter: charge(),
            count: Value::Extended(ExtendedValue::PowerOfTappedCostCreature),
        },
    )
    .only_as_sorcery();
    let at_five = |layer, modification| StaticContinuous {
        layer,
        affected: AffectedSelector::Source,
        modification,
        condition: Some(StaticCondition::SourceCounterAtLeast {
            counter: charge(),
            count: STATION_CHARGE,
        }),
    };
    let animate: StaticAbility = at_five(
        Layer::Type,
        Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
        },
    )
    .into();
    let flying: StaticAbility =
        at_five(Layer::Ability, Modification::AddKeyword(Keyword::Flying)).into();
    let trample: StaticAbility =
        at_five(Layer::Ability, Modification::AddKeyword(Keyword::Trample)).into();
    CardDefinition {
        rules_text: "When this Spacecraft enters, destroy target noncreature permanent. Then this Spacecraft deals 4 damage to each creature.\nStation (Tap another creature you control: Put charge counters equal to its power on this Spacecraft. Station only as a sorcery. It's an artifact creature at 5+.)\n5+ | Flying, trample".into(),
        power: Some(10),
        toughness: Some(10),
        abilities: Abilities {
            activated: on_battlefield(vec![station]),
            triggered: on_battlefield(vec![enters_trigger]),
            static_abilities: on_battlefield(vec![animate, flying, trample]),
        },
        ..CardDefinition {
            name: "Extinguisher Battleship".into(),
            oracle_id: "cce3dcc3-57bb-4b95-8b70-337c67bb3c4e".into(),
            mana_cost: Some(cost(&[M8])),
            card_types: vec![CardType::Artifact],
            subtypes: subtypes(&["Spacecraft"]),
            ..Default::default()
        }
    }
}

fn sundering_titan() -> CardDefinition {
    let enters = enters(
        ExtendedEffect::DestroyOneBasicLandOfEachType.into(),
        "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.",
    );
    let leaves = TriggeredAbility {
        trigger: TriggerEvent::LeavesZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: ExtendedEffect::DestroyOneBasicLandOfEachType.into(),
        needs_targets: false,
        target_optional: false,
        description: "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.".into(),
    };
    CardDefinition {
        rules_text: "When this creature enters or leaves the battlefield, choose a land of each basic land type, then destroy those lands.".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters, leaves]),
            ..Default::default()
        },
        ..CardDefinition {
            name: "Sundering Titan".into(),
            oracle_id: "d17d071d-dbee-4d65-8435-137f35cd89ca".into(),
            mana_cost: Some(cost(&[M8])),
            card_types: vec![CardType::Artifact, CardType::Creature],
            subtypes: subtypes(&["Golem"]),
            power: Some(7),
            toughness: Some(10),
            ..Default::default()
        }
    }
}
