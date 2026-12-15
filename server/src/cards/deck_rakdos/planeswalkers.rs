use std::collections::BTreeMap;

use super::super::builders::{
    any_target, card_type, chosen, cost, on_battlefield, subtypes, B, FIRST_TARGET, M1, M2, R, U,
};
use crate::game::ability::{Abilities, ActivatedAbility, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::CastingRules;
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, StaticCondition, StaticContinuous,
};
use crate::game::counter::CounterType;
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::supplemental::{PermanentChoice, SupplementalEffect};
use crate::game::effect::{
    ControllerFilter, Effect, PlayerSpec, TargetKind, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

const KAITO_LOYALTY: u32 = 4;
const KAITO_CREATURE_POWER: i32 = 3;
const KAITO_CREATURE_TOUGHNESS: i32 = 4;
const KAITO_SURVEIL: u32 = 2;
const KAITO_STUN_COUNTERS: u32 = 2;
const EMBLEM_NINJA_BONUS: i32 = 1;
const NINJA: &str = "Ninja";
const LILIANA_LOYALTY: u32 = 3;
const OB_LOYALTY: u32 = 3;
const OB_LIFE: u32 = 2;
const OB_DRAW: u32 = 7;
const DEVIL_DAMAGE: u32 = 1;
const DEVIL_POWER: i32 = 1;
const DEVIL_TOUGHNESS: i32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![kaito(), liliana(), ob_nixilis()]
}

fn kaito() -> CardDefinition {
    // CR 702.49a
    let ninjutsu = ActivatedAbility::on_stack(
        vec![
            crate::game::ability::AbilityCost::Mana(cost(&[M1, U, B])),
            crate::game::ability::AbilityCost::ReturnUnblockedAttacker,
        ],
        SupplementalEffect::Ninjutsu.into(),
    );
    let creature_condition = StaticCondition::All(vec![
        StaticCondition::DuringYourTurn,
        StaticCondition::SourceHasCounter(CounterType::Loyalty),
    ]);
    let creature_types = StaticContinuous {
        layer: Layer::Type,
        affected: AffectedSelector::Source,
        modification: Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![NINJA.into()],
            supertypes: vec![],
        },
        condition: Some(creature_condition.clone()),
    };
    let creature_pt = StaticContinuous {
        layer: Layer::PowerToughnessB,
        affected: AffectedSelector::Source,
        modification: Modification::SetPT {
            power: KAITO_CREATURE_POWER,
            toughness: KAITO_CREATURE_TOUGHNESS,
        },
        condition: Some(creature_condition.clone()),
    };
    let hexproof = StaticContinuous {
        layer: Layer::Ability,
        affected: AffectedSelector::Source,
        modification: Modification::AddKeyword(crate::game::keyword::Keyword::Hexproof),
        condition: Some(creature_condition),
    };
    let emblem = SupplementalEffect::CreateEmblem {
        abilities: vec![StaticAbility::Continuous(StaticContinuous {
            layer: Layer::PowerToughnessC,
            affected: AffectedSelector::Filter(AffectedFilter {
                controller: ControllerFilter::You,
                card_types: vec![],
                subtypes: vec![NINJA.into()],
                supertypes: vec![],
                excluded_supertypes: vec![],
                exclude_source: false,
            }),
            modification: Modification::ModifyPT {
                power: EMBLEM_NINJA_BONUS,
                toughness: EMBLEM_NINJA_BONUS,
            },
            condition: None,
        })],
    };
    let surveil = Effect::Sequence(vec![
        Effect::Surveil {
            count: Value::Constant(KAITO_SURVEIL),
            player: PlayerSpec::Controller,
        },
        Effect::DrawCards {
            count: Value::Extended(ExtendedValue::OpponentsWhoLostLifeThisTurn),
            player: PlayerSpec::Controller,
        },
    ]);
    let stun = Effect::Sequence(vec![
        Effect::Tap {
            target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
        },
        Effect::AddCounters {
            target: chosen(FIRST_TARGET, vec![TargetKind::Creature]),
            counter: CounterType::Stun,
            count: Value::Constant(KAITO_STUN_COUNTERS),
        },
    ]);
    CardDefinition {
        name: "Kaito, Bane of Nightmares".into(),
        oracle_id: "fa43077b-5d8b-4fb1-8dda-2a9185e6715e".into(),
        mana_cost: Some(cost(&[M2, U, B])),
        colors: vec![Color::Black, Color::Blue],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Kaito"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(KAITO_LOYALTY),
        rules_text: "Ninjutsu {1}{U}{B} ({1}{U}{B}, Return an unblocked attacker you control to hand: Put this card onto the battlefield from your hand tapped and attacking.)\nDuring your turn, as long as Kaito has one or more loyalty counters on him, he's a 3/4 Ninja creature and has hexproof.\n+1: You get an emblem with \"Ninjas you control get +1/+1.\"\n0: Surveil 2. Then draw a card for each opponent who lost life this turn.\n−2: Tap target creature. Put two stun counters on it.".into(),
        abilities: Abilities {
            activated: [(ZoneType::Hand, vec![ninjutsu]), (ZoneType::Battlefield, vec![
                ActivatedAbility::loyalty(1, emblem.into()),
                ActivatedAbility::loyalty(0, surveil),
                ActivatedAbility::loyalty(-2, stun),
            ])]
            .into_iter()
            .collect(),
            static_abilities: on_battlefield(vec![
                StaticAbility::Continuous(creature_types),
                StaticAbility::Continuous(creature_pt),
                StaticAbility::Continuous(hexproof),
            ]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn liliana() -> CardDefinition {
    let each_discards = ActivatedAbility::loyalty(
        1,
        Effect::Discard {
            count: Value::Constant(1),
            player: PlayerSpec::Each,
        },
    );
    let sacrifice = ActivatedAbility::loyalty(
        -2,
        SupplementalEffect::ChooseControlledPermanent {
            chooser: PlayerSpec::TargetPlayer(FIRST_TARGET),
            candidates: PermanentChoice::Matching(vec![card_type(CardType::Creature)]),
            action: crate::game::effect::extended::ObjectAction::Sacrifice,
        }
        .into(),
    );
    let piles = ActivatedAbility::loyalty(
        -6,
        SupplementalEffect::LilianaPiles {
            player: PlayerSpec::TargetPlayer(FIRST_TARGET),
        }
        .into(),
    );
    CardDefinition {
        name: "Liliana of the Veil".into(),
        oracle_id: "0ba134d8-ee7d-48ec-8dc6-57942b8e9261".into(),
        mana_cost: Some(cost(&[M1, B, B])),
        colors: vec![Color::Black],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Liliana"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(LILIANA_LOYALTY),
        rules_text: "+1: Each player discards a card.\n−2: Target player sacrifices a creature.\n−6: Separate all permanents target player controls into two piles. That player sacrifices all permanents in the pile of their choice.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![each_discards, sacrifice, piles]),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn devil() -> TokenDefinition {
    let dies = TriggeredAbility {
        trigger: TriggerEvent::ZoneTransition {
            from: ZoneType::Battlefield,
            to: ZoneType::Graveyard,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: Effect::DealDamage {
            amount: Value::Constant(DEVIL_DAMAGE),
            target: chosen(FIRST_TARGET, any_target()),
        },
        needs_targets: true,
        target_optional: false,
        description: "When this token dies, it deals 1 damage to any target.".into(),
    };
    TokenDefinition {
        name: "Devil".into(),
        card_types: vec![CardType::Creature],
        subtypes: vec!["Devil".into()],
        colors: vec![Color::Red],
        power: Some(DEVIL_POWER),
        toughness: Some(DEVIL_TOUGHNESS),
        keywords: BTreeMap::new(),
        abilities: Abilities {
            triggered: on_battlefield(vec![dies]),
            ..Default::default()
        },
    }
}

fn ob_nixilis() -> CardDefinition {
    let plus_one = ActivatedAbility::loyalty(
        1,
        SupplementalEffect::EachOpponentLoseLifeUnlessDiscard {
            amount: OB_LIFE,
            gain: OB_LIFE,
        }
        .into(),
    );
    let devil_token = ActivatedAbility::loyalty(
        -2,
        Effect::CreateToken {
            token: TokenSource::Defined(Box::new(devil())),
            count: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
    );
    let minus_seven = ActivatedAbility::loyalty(
        -7,
        Effect::Sequence(vec![
            Effect::DrawCards {
                count: Value::Constant(OB_DRAW),
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            },
            Effect::LoseLife {
                amount: Value::Constant(OB_DRAW),
                player: PlayerSpec::TargetPlayer(FIRST_TARGET),
            },
        ]),
    );
    CardDefinition {
        name: "Ob Nixilis, the Adversary".into(),
        oracle_id: "a6abb6af-7ea2-43f3-8718-2a077ad0c947".into(),
        mana_cost: Some(cost(&[M1, B, R])),
        colors: vec![Color::Black, Color::Red],
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&["Nixilis"]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(OB_LOYALTY),
        rules_text: "Casualty X. The copy isn't legendary and has starting loyalty X. (As you cast this spell, you may sacrifice a creature with power X. When you do, copy this spell. The copy becomes a token.)\n+1: Each opponent loses 2 life unless they discard a card. If you control a Demon or Devil, you gain 2 life.\n−2: Create a 1/1 red Devil creature token with \"When this token dies, it deals 1 damage to any target.\"\n−7: Target player draws seven cards and loses 7 life.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_one, devil_token, minus_seven]),
            ..Default::default()
        },
        casting: CastingRules {
            casualty: true,
            ..Default::default()
        },
        ..Default::default()
    }
}
