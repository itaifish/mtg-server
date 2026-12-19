use super::super::builders::{
    card_type, chosen, cost, instant, not, restricted, FIRST_TARGET, M1, U,
};
use super::texts::{STUBBORN_DENIAL_ID, STUBBORN_DENIAL_TEXT};
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::extended::{ExtendedEffect, ObjectRef};
use crate::game::effect::{Condition, ControllerFilter, Effect, Filter, Selector, TargetKind};
use crate::game::mana::Color;

/// CR 207.2c (ferocious): "a creature with power 4 or greater".
const FEROCIOUS_POWER: i32 = 4;

pub(super) fn cards() -> Vec<CardDefinition> {
    vec![stubborn_denial()]
}

/// CR 608.2h: the ferocious condition is read as the spell resolves.
fn stubborn_denial() -> CardDefinition {
    let spell = || {
        chosen(
            FIRST_TARGET,
            vec![restricted(
                TargetKind::Spell,
                ControllerFilter::Any,
                vec![not(card_type(CardType::Creature))],
            )],
        )
    };
    let ferocious = Condition::ControlPermanent(Selector::Creatures {
        controller: ControllerFilter::You,
        filters: vec![Filter::PowerGreaterOrEqual(FEROCIOUS_POWER)],
    });
    CardDefinition {
        rules_text: STUBBORN_DENIAL_TEXT.into(),
        ..instant(
            "Stubborn Denial",
            STUBBORN_DENIAL_ID,
            cost(&[U]),
            &[Color::Blue],
            Effect::Conditional {
                condition: ferocious,
                then_effect: Box::new(Effect::Counter { target: spell() }),
                else_effect: Some(Box::new(
                    ExtendedEffect::CounterUnlessPays {
                        entry: ObjectRef::Spec(spell()),
                        cost: cost(&[M1]),
                    }
                    .into(),
                )),
            },
        )
    }
}
