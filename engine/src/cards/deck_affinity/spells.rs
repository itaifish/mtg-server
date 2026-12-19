use super::super::builders::{
    any_target, card_type, chosen, cost, instant, not, on_battlefield, restricted, sorcery,
    FIRST_TARGET, M1, M2, R, U,
};
use super::lands::pay_life_or_tapped;
use super::metalcraft;
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType};
use crate::game::casting::CastingRules;
use crate::game::effect::extended::{ExtendedEffect, ExtendedFilter, ObjectRef};
use crate::game::effect::{
    ControllerFilter, Effect, Filter, Selector, TargetKind, TargetSpec, Value,
};
use crate::game::mana::{Color, ManaSymbol, ManaType};

const BLAST_DAMAGE: u32 = 2;
const METALCRAFT_BLAST_DAMAGE: u32 = 4;
const WHIPFLARE_DAMAGE: u32 = 2;
const SPRINGS_LIFE: u32 = 3;
/// Metallic Rebuke: "unless its controller pays {3}".
const REBUKE_TAX: ManaSymbol = ManaSymbol::Generic(3);

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![
        sink_into_stupor(),
        consign_to_memory(),
        galvanic_blast(),
        shattering_spree(),
        whipflare(),
        metallic_rebuke(),
    ]
}

/// CR 712.1, 712.12: the front face is the instant, and the back face is a land
/// that is played in place of casting the front.
fn sink_into_stupor() -> CardDefinition {
    let opponents = |kind| restricted(kind, ControllerFilter::Opponent, vec![]);
    let nonland_permanent = restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![not(card_type(CardType::Land))],
    );
    let soporific_springs = CardDefinition {
        name: "Soporific Springs".into(),
        oracle_id: "bcc6eece-75ea-494c-b33a-d4477d504e0b".into(),
        card_types: vec![CardType::Land],
        rules_text: "As this land enters, you may pay 3 life. If you don't, it enters tapped.\n{T}: Add {U}.".into(),
        abilities: Abilities {
            activated: on_battlefield(vec![ActivatedAbility::tap_for(ManaType::Blue)]),
            static_abilities: on_battlefield(vec![pay_life_or_tapped(SPRINGS_LIFE)]),
            ..Default::default()
        },
        modal: true,
        ..Default::default()
    };
    CardDefinition {
        rules_text:
            "Return target spell or nonland permanent an opponent controls to its owner's hand."
                .into(),
        back_face: Some(Box::new(soporific_springs)),
        modal: true,
        ..instant(
            "Sink into Stupor",
            "bcc6eece-75ea-494c-b33a-d4477d504e0b",
            cost(&[M1, U, U]),
            &[Color::Blue],
            Effect::Bounce {
                target: chosen(
                    FIRST_TARGET,
                    vec![opponents(TargetKind::Spell), nonland_permanent],
                ),
            },
        )
    }
}

/// CR 113.7, 115.1: a triggered ability on the stack is an object that can
/// be targeted.
fn triggered_ability() -> TargetKind {
    restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![Filter::Extended(ExtendedFilter::TriggeredAbility)],
    )
}

fn consign_to_memory() -> CardDefinition {
    let colorless_spell = restricted(
        TargetKind::Spell,
        ControllerFilter::Any,
        vec![not(Filter::Extended(ExtendedFilter::Colored))],
    );
    CardDefinition {
        rules_text: "Replicate {1} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nCounter target triggered ability or colorless spell.".into(),
        casting: CastingRules {
            replicate: Some(cost(&[M1])),
            ..Default::default()
        },
        ..instant(
            "Consign to Memory",
            "16c39265-72d9-4c86-a961-8dd38ff9adcd",
            cost(&[U]),
            &[Color::Blue],
            ExtendedEffect::CounterSpell {
                spell: ObjectRef::Spec(chosen(
                    FIRST_TARGET,
                    vec![triggered_ability(), colorless_spell],
                )),
            }
            .into(),
        )
    }
}

fn galvanic_blast() -> CardDefinition {
    let damage = |amount| Effect::DealDamage {
        amount: Value::Constant(amount),
        target: chosen(FIRST_TARGET, any_target()),
    };
    CardDefinition {
        rules_text: "Galvanic Blast deals 2 damage to any target.\nMetalcraft — Galvanic Blast deals 4 damage instead if you control three or more artifacts.".into(),
        ..instant(
            "Galvanic Blast",
            "d211c03a-03cd-40c5-b7c8-ada352fd01a6",
            cost(&[R]),
            &[Color::Red],
            Effect::Conditional {
                condition: metalcraft(),
                then_effect: Box::new(damage(METALCRAFT_BLAST_DAMAGE)),
                else_effect: Some(Box::new(damage(BLAST_DAMAGE))),
            },
        )
    }
}

fn shattering_spree() -> CardDefinition {
    CardDefinition {
        rules_text: "Replicate {R} (When you cast this spell, copy it for each time you paid its replicate cost. You may choose new targets for the copies.)\nDestroy target artifact.".into(),
        casting: CastingRules {
            replicate: Some(cost(&[R])),
            ..Default::default()
        },
        ..sorcery(
            "Shattering Spree",
            "fe725b27-49ef-41bc-91f9-9cd9871ad863",
            cost(&[R]),
            &[Color::Red],
            Effect::Destroy {
                target: chosen(FIRST_TARGET, vec![TargetKind::Artifact]),
            },
        )
    }
}

fn whipflare() -> CardDefinition {
    CardDefinition {
        rules_text: "Whipflare deals 2 damage to each nonartifact creature.".into(),
        ..sorcery(
            "Whipflare",
            "a6b599db-8d45-4a11-9765-ae7eb235b4b2",
            cost(&[M1, R]),
            &[Color::Red],
            Effect::DealDamage {
                amount: Value::Constant(WHIPFLARE_DAMAGE),
                target: TargetSpec::Each(Selector::Creatures {
                    controller: ControllerFilter::Any,
                    filters: vec![not(card_type(CardType::Artifact))],
                }),
            },
        )
    }
}

fn metallic_rebuke() -> CardDefinition {
    CardDefinition {
        rules_text: "Improvise (Your artifacts can help cast this spell. Each artifact you tap after you're done activating mana abilities pays for {1}.)\nCounter target spell unless its controller pays {3}.".into(),
        casting: CastingRules {
            improvise: true,
            ..Default::default()
        },
        ..instant(
            "Metallic Rebuke",
            "c4920e95-a6fc-4373-a0d6-244f51851364",
            cost(&[M2, U]),
            &[Color::Blue],
            ExtendedEffect::CounterUnlessPays {
                entry: ObjectRef::Spec(chosen(FIRST_TARGET, vec![TargetKind::Spell])),
                cost: cost(&[REBUKE_TAX]),
            }
            .into(),
        )
    }
}
