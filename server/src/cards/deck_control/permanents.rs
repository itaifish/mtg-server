use std::collections::BTreeMap;

use super::super::builders::{
    artifact, chosen, cost, enters, filter, on_battlefield, restricted, vanilla, FIRST_TARGET, M1,
    M2, M3, W,
};
use super::as_enters;
use crate::game::ability::{
    Abilities, AbilityCost, ActivatedAbility, StaticAbility, TriggeredAbility,
};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{ControlRule, RuleAbility};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{ControllerFilter, Effect, LibraryFilter, PlayerSpec, TargetKind, Value};
use crate::game::event::EventModification;
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const SCEPTER_MANA_VALUE: u32 = 2;
const ONE: u32 = 1;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![solitude(), isochron_scepter(), sanctum_prelate()]
}

fn solitude() -> CardDefinition {
    let other_creature = || {
        chosen(
            FIRST_TARGET,
            vec![restricted(
                TargetKind::Creature,
                ControllerFilter::Any,
                vec![filter(ExtendedFilter::OtherThanSource)],
            )],
        )
    };
    let exile = TriggeredAbility {
        target_optional: true,
        ..enters(
            ControlEffect::ForTargetController {
                target: other_creature(),
                first: Box::new(Effect::Exile {
                    target: other_creature(),
                }),
                then: Box::new(Effect::GainLife {
                    amount: Value::X,
                    player: PlayerSpec::Controller,
                }),
                power_as_x: true,
            }
            .into(),
            "When this creature enters, exile up to one other target creature. That creature's controller gains life equal to its power.",
        )
    };
    CardDefinition {
        rules_text: "Flash\nLifelink\nWhen this creature enters, exile up to one other target creature. That creature's controller gains life equal to its power.\nEvoke—Exile a white card from your hand.".into(),
        keywords: BTreeMap::from([(Keyword::Flash, ONE), (Keyword::Lifelink, ONE)]),
        abilities: Abilities {
            triggered: on_battlefield(vec![exile]),
            ..Default::default()
        },
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::evoke_by_exiling(vec![Color::White])],
            ..Default::default()
        },
        ..vanilla(
            "Solitude",
            "dcb9c2a7-ae54-4ddc-a567-640bf4bf4366",
            cost(&[M3, W, W]),
            &[Color::White],
            3,
            2,
            &["Elemental", "Incarnation"],
        )
    }
}

/// CR 207.2c (imprint): the exiled card is linked to this artifact, and
/// the activated ability copies that card.
fn isochron_scepter() -> CardDefinition {
    let imprint = enters(
        Effect::Imprint {
            filter: LibraryFilter {
                card_types: vec![CardType::Instant],
                mana_value_at_most: Some(SCEPTER_MANA_VALUE),
                ..Default::default()
            },
        },
        "Imprint — When this artifact enters, you may exile an instant card with mana value 2 or less from your hand.",
    );
    let copy = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M2])), AbilityCost::TapSelf],
        ControlEffect::CastCopyOfImprinted.into(),
    );
    CardDefinition {
        rules_text: "Imprint — When this artifact enters, you may exile an instant card with mana value 2 or less from your hand.\n{2}, {T}: You may copy the exiled card. If you do, you may cast the copy without paying its mana cost.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![copy]),
            triggered: on_battlefield(vec![imprint]),
            ..Default::default()
        },
        ..artifact(
            "Isochron Scepter",
            "ddd649f4-dbaf-48ec-8ff7-95581257772d",
            cost(&[M2]),
        )
    }
}

fn sanctum_prelate() -> CardDefinition {
    let forbid: StaticAbility =
        RuleAbility::from(ControlRule::NoncreatureSpellsWithChosenManaValueCantBeCast).into();
    CardDefinition {
        rules_text: "As this creature enters, choose a number.\nNoncreature spells with mana value equal to the chosen number can't be cast.".into(),
        abilities: Abilities {
            static_abilities: on_battlefield(vec![
                as_enters(EventModification::ChooseNumber),
                forbid,
            ]),
            ..Default::default()
        },
        ..vanilla(
            "Sanctum Prelate",
            "7e0cdba8-45e0-4fe5-b440-2d8fcf4d6b2b",
            cost(&[M1, W, W]),
            &[Color::White],
            2,
            2,
            &["Human", "Cleric"],
        )
    }
}
