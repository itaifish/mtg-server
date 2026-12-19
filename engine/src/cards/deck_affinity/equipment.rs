use super::super::builders::{
    artifact, chosen, cost, enters, on_battlefield, restricted, subtypes, FIRST_TARGET, M1, M2,
};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, Supertype};
use crate::game::continuous::{AffectedSelector, Duration, Layer, Modification, StaticContinuous};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{ControllerFilter, Effect, Selector, TargetKind, TargetSpec};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaCost;
use crate::game::state::EQUIPMENT_SUBTYPE;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![shadowspear(), skateboard()]
}

/// CR 702.6a: "Equip [cost]" means "[Cost]: Attach this permanent to target
/// creature you control. Activate only as a sorcery."
pub(in crate::cards) fn equip(mana: ManaCost) -> ActivatedAbility {
    let creature_you_control = restricted(TargetKind::Creature, ControllerFilter::You, vec![]);
    ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(mana)],
        ExtendedEffect::Attach {
            target: chosen(FIRST_TARGET, vec![creature_you_control]),
        }
        .into(),
    )
    .only_as_sorcery()
}

/// CR 301.5a: "Equipped creature gets" and "has".
fn equipped(layer: Layer, modification: Modification) -> StaticAbility {
    StaticAbility::Continuous(StaticContinuous {
        layer,
        affected: AffectedSelector::AttachedTo,
        modification,
        condition: None,
    })
}

pub(in crate::cards) fn equipped_has(keyword: Keyword) -> StaticAbility {
    equipped(Layer::Ability, Modification::AddKeyword(keyword))
}

pub(in crate::cards) fn equipped_gets(power: i32, toughness: i32) -> StaticAbility {
    equipped(
        Layer::PowerToughnessC,
        Modification::ModifyPT { power, toughness },
    )
}

/// "Permanents your opponents control lose [keyword] until end of turn."
fn opponents_lose(keyword: Keyword) -> Effect {
    ExtendedEffect::Continuous {
        target: TargetSpec::Each(Selector::Permanents {
            controller: ControllerFilter::Opponent,
            filters: vec![],
        }),
        layer: Layer::Ability,
        modification: Modification::RemoveKeyword(keyword),
        duration: Duration::UntilEndOfTurn,
    }
    .into()
}

pub(in crate::cards) fn equipment(
    name: &str,
    oracle_id: &str,
    mana_cost: ManaCost,
) -> CardDefinition {
    CardDefinition {
        subtypes: subtypes(&[EQUIPMENT_SUBTYPE]),
        ..artifact(name, oracle_id, mana_cost)
    }
}

fn shadowspear() -> CardDefinition {
    let strip = ActivatedAbility::on_stack(
        vec![AbilityCost::Mana(cost(&[M1]))],
        Effect::Sequence(vec![
            opponents_lose(Keyword::Hexproof),
            opponents_lose(Keyword::Indestructible),
        ]),
    );
    CardDefinition {
        rules_text: "Equipped creature gets +1/+1 and has trample and lifelink.\n{1}: Permanents your opponents control lose hexproof and indestructible until end of turn.\nEquip {2}".into(),
        supertypes: vec![Supertype::Legendary],
        abilities: Abilities {
            activated: on_battlefield(vec![strip, equip(cost(&[M2]))]),
            static_abilities: on_battlefield(vec![
                equipped_gets(1, 1),
                equipped_has(Keyword::Trample),
                equipped_has(Keyword::Lifelink),
            ]),
            ..Default::default()
        },
        ..equipment(
            "Shadowspear",
            "8b27326f-e7b8-4a4d-b589-df459246d19a",
            cost(&[M1]),
        )
    }
}

fn skateboard() -> CardDefinition {
    let tap = enters(
        Effect::Tap {
            target: chosen(FIRST_TARGET, vec![TargetKind::Permanent]),
        },
        "When this Equipment enters, tap target permanent.",
    );
    CardDefinition {
        rules_text: "When this Equipment enters, tap target permanent.\nEquipped creature gets +1/+0 and has haste.\nEquip {1} ({1}: Attach to target creature you control. Equip only as a sorcery.)".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![equip(cost(&[M1]))]),
            triggered: on_battlefield(vec![tap]),
            static_abilities: on_battlefield(vec![
                equipped_gets(1, 0),
                equipped_has(Keyword::Haste),
            ]),
        },
        ..equipment(
            "Skateboard",
            "decfde5e-ea53-4b15-8f69-51da7ef39d15",
            cost(&[M1]),
        )
    }
}
