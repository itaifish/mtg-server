use super::super::builders::{cost, on_battlefield, subtypes, FIRST_TARGET, M4, M7};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::continuous::RuleAbility;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{ControllerFilter, Effect, LibraryFilter, PlayerSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::mana::ManaType;
use crate::game::zone::ZoneType;

use super::super::builders::{chosen, colored, not, triggered};
use super::{colored_permanent, noncreature_artifact, ONE};

const PLANESWALKER_UGIN: &str = "Ugin";
const PLANESWALKER_KARN: &str = "Karn";

pub(super) fn karn_the_great_creator() -> CardDefinition {
    let no_artifact_abilities = RuleAbility::CantActivateAbilities {
        controller: ControllerFilter::Opponent,
        card_types: vec![CardType::Artifact],
        except_mana_abilities: false,
    };
    let animate = ActivatedAbility::loyalty(
        1,
        ExtendedEffect::AnimateArtifact {
            target: chosen(FIRST_TARGET, vec![noncreature_artifact()]),
        }
        .into(),
    )
    .optional_target();
    let wish = ActivatedAbility::loyalty(-2, ExtendedEffect::WishForArtifact.into());
    CardDefinition {
        name: "Karn, the Great Creator".into(),
        oracle_id: "a20dd48d-d344-4db1-b0e9-a2b71c3cc9d1".into(),
        mana_cost: Some(cost(&[M4])),
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&[PLANESWALKER_KARN]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(5),
        rules_text: "Activated abilities of artifacts your opponents control can't be activated.\n+1: Until your next turn, up to one target noncreature artifact becomes an artifact creature with power and toughness each equal to its mana value.\n-2: You may reveal an artifact card you own from outside the game or choose a face-up artifact card you own in exile. Put that card into your hand.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![animate, wish]),
            static_abilities: on_battlefield(vec![no_artifact_abilities.into()]),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn ugin_eye_of_the_storms() -> CardDefinition {
    let mut cast_trigger = triggered(
        TriggerEvent::SpellCast,
        vec![TriggerFilter::IsSelf],
        Effect::Exile {
            target: chosen(FIRST_TARGET, vec![colored_permanent()]),
        },
        "When you cast this spell, exile up to one target permanent that's one or more colors.",
    );
    cast_trigger.target_optional = true;
    let mut colorless_spell_trigger = triggered(
        TriggerEvent::SpellCast,
        vec![
            TriggerFilter::ControlledBy(TriggerPlayerRef::You),
            TriggerFilter::ObjectMatches(vec![not(colored())]),
        ],
        Effect::Exile {
            target: chosen(FIRST_TARGET, vec![colored_permanent()]),
        },
        "Whenever you cast a colorless spell, exile up to one target permanent that's one or more colors.",
    );
    colorless_spell_trigger.target_optional = true;
    let plus_two = ActivatedAbility::loyalty(
        2,
        Effect::Sequence(vec![
            Effect::GainLife {
                amount: Value::Constant(3),
                player: PlayerSpec::Controller,
            },
            Effect::DrawCards {
                count: ONE,
                player: PlayerSpec::Controller,
            },
        ]),
    );
    let zero = ActivatedAbility::loyalty(
        0,
        Effect::AddMana {
            mana_type: ManaType::Colorless,
            amount: Value::Constant(3),
            player: PlayerSpec::Controller,
        },
    );
    let minus_eleven = ActivatedAbility::loyalty(
        -11,
        ExtendedEffect::SearchLibraryForFreeCast {
            filter: LibraryFilter {
                not_card_types: vec![CardType::Land],
                colorless: true,
                ..Default::default()
            },
        }
        .into(),
    );
    let mut triggered_abilities = on_battlefield(vec![colorless_spell_trigger]);
    triggered_abilities.insert(ZoneType::Stack, vec![cast_trigger]);
    CardDefinition {
        name: "Ugin, Eye of the Storms".into(),
        oracle_id: "5c58353a-fd60-4528-bf0d-669626cda0b2".into(),
        mana_cost: Some(cost(&[M7])),
        card_types: vec![CardType::Planeswalker],
        subtypes: subtypes(&[PLANESWALKER_UGIN]),
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(7),
        rules_text: "When you cast this spell, exile up to one target permanent that's one or more colors.\nWhenever you cast a colorless spell, exile up to one target permanent that's one or more colors.\n+2: You gain 3 life and draw a card.\n0: Add {C}{C}{C}.\n-11: Search your library for any number of colorless nonland cards, exile them, then shuffle. Until end of turn, you may cast those cards without paying their mana costs.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![plus_two, zero, minus_eleven]),
            triggered: triggered_abilities,
            ..Default::default()
        },
        ..Default::default()
    }
}
