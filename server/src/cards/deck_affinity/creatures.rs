use std::collections::BTreeMap;

use super::super::builders::{
    card_type, chosen, cost, enters, enters_with, on_battlefield, restricted, subtypes, triggered,
    FIRST_TARGET, M1, M2, M5, M6, R, U,
};
use super::tokens::drone;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{AffectedSelector, Duration, Layer, Modification, StaticContinuous};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    ExtendedCondition, ExtendedEffect, ExtendedFilter, ExtendedTargetKind, ExtendedValue,
};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, Filter, PlayerSpec, Selector, TargetKind, TargetSpec,
    TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaSymbol};
use crate::game::zone::ZoneType;

const EMRY_MILL: u32 = 4;
const KRANG_HAND_SIZE: u32 = 4;
const KAPPA_WARD: u32 = 4;
/// CR 702.43a: modular 1.
const RAVAGER_MODULAR: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        arcbound_ravager(),
        emry_lurker_of_the_loch(),
        pinnacle_emissary(),
        kappa_cannoneer(),
        krang_master_mind(),
    ]
}

fn artifact_creature(
    name: &str,
    oracle_id: &str,
    symbols: &[ManaSymbol],
    colors: &[Color],
    (power, toughness): (i32, i32),
    creature_types: &[&str],
) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        oracle_id: oracle_id.into(),
        mana_cost: Some(cost(symbols)),
        colors: colors.to_vec(),
        card_types: vec![CardType::Artifact, CardType::Creature],
        subtypes: subtypes(creature_types),
        power: Some(power),
        toughness: Some(toughness),
        ..Default::default()
    }
}

fn plus_one_counter_on_self() -> Effect {
    Effect::AddCounters {
        target: TargetSpec::Source,
        counter: CounterType::plus_one_plus_one(),
        count: Value::Constant(1),
    }
}

/// CR 702.43a: "This creature enters with N +1/+1 counters on it. When it
/// dies, you may put its +1/+1 counters on target artifact creature."
fn modular(count: u32) -> (StaticAbility, TriggeredAbility) {
    let enters_with_counters =
        enters_with(CounterType::plus_one_plus_one(), Value::Constant(count));
    let artifact_creature = restricted(
        TargetKind::Creature,
        ControllerFilter::Any,
        vec![card_type(CardType::Artifact)],
    );
    let move_counters = ExtendedEffect::May {
        effect: Effect::AddCounters {
            target: chosen(FIRST_TARGET, vec![artifact_creature]),
            counter: CounterType::plus_one_plus_one(),
            count: Value::Extended(ExtendedValue::CountersOnSource(
                CounterType::plus_one_plus_one(),
            )),
        },
        description: "Put its +1/+1 counters on target artifact creature?".into(),
    };
    let dies = triggered(
        TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        vec![TriggerFilter::IsSelf],
        move_counters.into(),
        "Modular: when this creature dies, you may put its +1/+1 counters on target artifact creature.",
    );
    (enters_with_counters, dies)
}

fn arcbound_ravager() -> CardDefinition {
    let sacrifice = ActivatedAbility::on_stack(
        vec![AbilityCost::Sacrifice {
            count: 1,
            filters: vec![card_type(CardType::Artifact)],
        }],
        plus_one_counter_on_self(),
    );
    let (enters_with_counters, dies) = modular(RAVAGER_MODULAR);
    CardDefinition {
        rules_text: "Sacrifice an artifact: Put a +1/+1 counter on this creature.\nModular 1 (This creature enters with a +1/+1 counter on it. When it dies, you may put its +1/+1 counters on target artifact creature.)".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![sacrifice]),
            triggered: on_battlefield(vec![dies]),
            static_abilities: on_battlefield(vec![enters_with_counters]),
        },
        ..artifact_creature(
            "Arcbound Ravager",
            "62e7e7b1-9887-4d15-b0e5-a8ddc711bd88",
            &[M2],
            &[],
            (0, 0),
            &["Beast"],
        )
    }
}

fn emry_lurker_of_the_loch() -> CardDefinition {
    let mill = enters(
        Effect::Mill {
            count: Value::Constant(EMRY_MILL),
            player: PlayerSpec::Controller,
        },
        "When Emry enters, mill four cards.",
    );
    let artifact_card_in_your_graveyard = restricted(
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard),
        ControllerFilter::You,
        vec![card_type(CardType::Artifact)],
    );
    let recast = ActivatedAbility::on_stack(
        vec![AbilityCost::TapSelf],
        ExtendedEffect::MayCastFromGraveyard {
            target: chosen(FIRST_TARGET, vec![artifact_card_in_your_graveyard]),
        }
        .into(),
    );
    CardDefinition {
        name: "Emry, Lurker of the Loch".into(),
        oracle_id: "da3e7d3d-2ca0-40c3-9602-fca37c92f507".into(),
        mana_cost: Some(cost(&[M2, U])),
        colors: vec![Color::Blue],
        card_types: vec![CardType::Creature],
        subtypes: subtypes(&["Merfolk", "Wizard"]),
        supertypes: vec![Supertype::Legendary],
        power: Some(1),
        toughness: Some(2),
        rules_text: "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nWhen Emry enters, mill four cards.\n{T}: Choose target artifact card in your graveyard. You may cast that card this turn. (You still pay its costs. Timing rules still apply.)".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![recast]),
            triggered: on_battlefield(vec![mill]),
            ..Default::default()
        },
        casting: CastingRules::affinity_for_artifacts(),
        ..Default::default()
    }
}

fn pinnacle_emissary() -> CardDefinition {
    let drone_on_artifact_cast = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![card_type(CardType::Artifact)]),
        ],
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(drone())),
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        "Whenever you cast an artifact spell, create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\"",
    );
    CardDefinition {
        rules_text: "Whenever you cast an artifact spell, create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\"\nWarp {U/R} (You may cast this card from your hand for its warp cost. Exile this creature at the beginning of the next end step, then you may cast it from exile on a later turn.)".into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![drone_on_artifact_cast]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::warp(cost(&[ManaSymbol::Hybrid(
                Color::Blue,
                Color::Red,
            )]))],
            ..Default::default()
        },
        ..artifact_creature(
            "Pinnacle Emissary",
            "522e8db5-857e-492f-afed-d60cd2ce3dcd",
            &[M1, U, R],
            &[Color::Blue, Color::Red],
            (3, 3),
            &["Robot"],
        )
    }
}

fn kappa_cannoneer() -> CardDefinition {
    let another_artifact_you_control = TriggerFilter::AllOf(vec![
        TriggerFilter::ObjectMatches(vec![card_type(CardType::Artifact)]),
        TriggerFilter::ControlledBy(TriggerPlayerRef::You),
    ]);
    let cant_be_blocked = ExtendedEffect::Continuous {
        target: TargetSpec::Source,
        layer: Layer::Ability,
        modification: Modification::AddKeyword(Keyword::Unblockable),
        duration: Duration::UntilEndOfTurn,
    };
    let grows = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![TriggerFilter::AnyOf(vec![
            TriggerFilter::IsSelf,
            another_artifact_you_control,
        ])],
        Effect::Sequence(vec![plus_one_counter_on_self(), cant_be_blocked.into()]),
        "Whenever this creature or another artifact you control enters, put a +1/+1 counter on this creature. It can't be blocked this turn.",
    );
    CardDefinition {
        rules_text: "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)\nWard {4}\nWhenever this creature or another artifact you control enters, put a +1/+1 counter on this creature. It can't be blocked this turn.".into(),
        keywords: BTreeMap::from([(Keyword::Ward(KAPPA_WARD), 1)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![grows]),
            ..Default::default()
        },
        casting: CastingRules {
            improvise: true,
            ..Default::default()
        },
        ..artifact_creature(
            "Kappa Cannoneer",
            "7fffbe7f-ad78-4bb6-a611-c37e495c6ee0",
            &[M5, U],
            &[Color::Blue],
            (4, 4),
            &["Turtle", "Warrior"],
        )
    }
}

fn krang_master_mind() -> CardDefinition {
    let draw = triggered(
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![
            TriggerFilter::IsSelf,
            TriggerFilter::InterveningIf(Condition::Extended(ExtendedCondition::HandSizeLessThan(
                KRANG_HAND_SIZE,
            ))),
        ],
        Effect::DrawCards {
            count: Value::Extended(ExtendedValue::CardsInHandBelow(KRANG_HAND_SIZE)),
            player: PlayerSpec::Controller,
        },
        "When Krang enters, if you have fewer than four cards in hand, draw cards equal to the difference.",
    );
    let other_artifacts = Selector::Permanents {
        controller: ControllerFilter::You,
        filters: vec![
            card_type(CardType::Artifact),
            Filter::Extended(ExtendedFilter::OtherThanSource),
        ],
    };
    let grows = StaticAbility::Continuous(StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Source,
        modification: Modification::ModifyPTPerCount {
            power: 1,
            toughness: 0,
            count: other_artifacts,
        },
        condition: None,
    });
    CardDefinition {
        rules_text: "Affinity for artifacts (This spell costs {1} less to cast for each artifact you control.)\nWhen Krang enters, if you have fewer than four cards in hand, draw cards equal to the difference.\nKrang gets +1/+0 for each other artifact you control.".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            triggered: on_battlefield(vec![draw]),
            static_abilities: on_battlefield(vec![grows]),
            ..Default::default()
        },
        casting: CastingRules::affinity_for_artifacts(),
        ..artifact_creature(
            "Krang, Master Mind",
            "52562194-4a97-40d2-aa73-7827f7834f2f",
            &[M6, U, U],
            &[Color::Blue],
            (1, 4),
            &["Utrom", "Warrior"],
        )
    }
}
