use std::collections::BTreeMap;

use super::super::builders::{cost, enters, on_battlefield, vanilla, M1, M2, M8, R, W};
use super::texts::{
    CONTAINMENT_PRIEST_ID, CONTAINMENT_PRIEST_TEXT, DRANNITH_MAGISTRATE_ID,
    DRANNITH_MAGISTRATE_TEXT, HEXING_SQUELCHER_ID, HEXING_SQUELCHER_TEXT, PLATINUM_EMPERION_ID,
    PLATINUM_EMPERION_TEXT, Q_STACKING_THE_DECK_ID, Q_STACKING_THE_DECK_TEXT,
};
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::casting::CastingRules;
use crate::game::continuous::{
    AffectedFilter, AffectedSelector, Layer, Modification, PonzaRule, RuleAbility, StaticContinuous,
};
use crate::game::effect::extended::ObjectRef;
use crate::game::effect::ponza::PonzaEffect;
use crate::game::effect::ControllerFilter;
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const ONE: u32 = 1;
const EMPERION_POWER: i32 = 8;
const EMPERION_TOUGHNESS: i32 = 8;
const Q_POWER: i32 = 4;
const Q_TOUGHNESS: i32 = 4;
const PRIEST_POWER: i32 = 2;
const PRIEST_TOUGHNESS: i32 = 2;
const MAGISTRATE_POWER: i32 = 1;
const MAGISTRATE_TOUGHNESS: i32 = 3;
const SQUELCHER_POWER: i32 = 2;
const SQUELCHER_TOUGHNESS: i32 = 2;
const SQUELCHER_WARD_LIFE: u32 = 2;
const SQUELCHER_WARD: &str = "Ward\u{2014}Pay 2 life.";
const Q_TRIGGER: &str = "When Q enters, shuffle your library, then exile cards from the top of your library until you exile a nonland card. That nonland card gains \"Exile a card from your hand: Create a copy of this card. You may cast the copy. Activate only during your turn and only if this card is exiled.\"";

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        platinum_emperion(),
        q_stacking_the_deck(),
        containment_priest(),
        drannith_magistrate(),
        hexing_squelcher(),
    ]
}

fn rule(rule: PonzaRule) -> StaticAbility {
    RuleAbility::Ponza(rule).into()
}

fn with_rule(rule_ability: PonzaRule) -> Abilities {
    Abilities {
        static_abilities: on_battlefield(vec![rule(rule_ability)]),
        ..Default::default()
    }
}

fn platinum_emperion() -> CardDefinition {
    CardDefinition {
        card_types: vec![CardType::Artifact, CardType::Creature],
        rules_text: PLATINUM_EMPERION_TEXT.into(),
        abilities: with_rule(PonzaRule::LifeTotalCantChange),
        ..vanilla(
            "Platinum Emperion",
            PLATINUM_EMPERION_ID,
            cost(&[M8]),
            &[],
            EMPERION_POWER,
            EMPERION_TOUGHNESS,
            &["Golem"],
        )
    }
}

fn q_stacking_the_deck() -> CardDefinition {
    CardDefinition {
        supertypes: vec![Supertype::Legendary],
        rules_text: Q_STACKING_THE_DECK_TEXT.into(),
        abilities: Abilities {
            triggered: on_battlefield(vec![enters(
                PonzaEffect::ShuffleThenExileUntilNonland.into(),
                Q_TRIGGER,
            )]),
            ..Default::default()
        },
        ..vanilla(
            "Q, Stacking the Deck",
            Q_STACKING_THE_DECK_ID,
            cost(&[M2, R, R]),
            &[Color::Red],
            Q_POWER,
            Q_TOUGHNESS,
            &["Q"],
        )
    }
}

fn containment_priest() -> CardDefinition {
    CardDefinition {
        rules_text: CONTAINMENT_PRIEST_TEXT.into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE)]),
        abilities: with_rule(PonzaRule::UncastCreaturesAreExiled),
        ..vanilla(
            "Containment Priest",
            CONTAINMENT_PRIEST_ID,
            cost(&[M1, W]),
            &[Color::White],
            PRIEST_POWER,
            PRIEST_TOUGHNESS,
            &["Human", "Cleric"],
        )
    }
}

fn drannith_magistrate() -> CardDefinition {
    CardDefinition {
        rules_text: DRANNITH_MAGISTRATE_TEXT.into(),
        abilities: with_rule(PonzaRule::OpponentsCastOnlyFromHand),
        ..vanilla(
            "Drannith Magistrate",
            DRANNITH_MAGISTRATE_ID,
            cost(&[M1, W]),
            &[Color::White],
            MAGISTRATE_POWER,
            MAGISTRATE_TOUGHNESS,
            &["Human", "Wizard"],
        )
    }
}

/// CR 702.21a: "Ward\u{2014}Pay 2 life."
fn ward_pay_life() -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::BecomesTarget,
        filters: vec![TriggerFilter::ControlledBy(TriggerPlayerRef::Opponent)],
        effect: PonzaEffect::CounterUnlessPaysLife {
            entry: ObjectRef::EventObject,
            life: SQUELCHER_WARD_LIFE,
        }
        .into(),
        needs_targets: false,
        target_optional: false,
        description: SQUELCHER_WARD.into(),
    }
}

fn hexing_squelcher() -> CardDefinition {
    let other_creatures_have_ward: StaticAbility = StaticContinuous {
        layer: Layer::Ability,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::You,
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source: true,
        }),
        modification: Modification::AddTriggeredAbility(Box::new(ward_pay_life())),
        condition: None,
    }
    .into();
    CardDefinition {
        rules_text: HEXING_SQUELCHER_TEXT.into(),
        casting: CastingRules {
            cant_be_countered: true,
            ..Default::default()
        },
        abilities: Abilities {
            triggered: on_battlefield(vec![ward_pay_life()]),
            static_abilities: on_battlefield(vec![
                rule(PonzaRule::YourSpellsCantBeCountered),
                other_creatures_have_ward,
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Hexing Squelcher",
            HEXING_SQUELCHER_ID,
            cost(&[M1, R]),
            &[Color::Red],
            SQUELCHER_POWER,
            SQUELCHER_TOUGHNESS,
            &["Goblin", "Sorcerer"],
        )
    }
}
