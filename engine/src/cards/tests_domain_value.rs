use super::tests_support::{game, life, permanent, ALICE, BOB};
use crate::engine::actions::tests_support::cast_and_resolve;
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::{Effect, PlayerSpec, Value};

const STARTING_LIFE: i32 = 20;
const FACTOR: u32 = 2;

fn gain(amount: Value) -> Effect {
    Effect::GainLife {
        amount,
        player: PlayerSpec::Controller,
    }
}

// CR 207.2c, 608.2h: the count is read as the effect resolves, for the
// controller of the effect.
#[test]
fn a_domain_value_counts_the_basic_land_types_of_the_effects_controller() {
    let mut state = game();
    permanent(&mut state, ALICE, "Steam Vents");
    permanent(&mut state, ALICE, "Plains");
    permanent(&mut state, BOB, "Forest");

    cast_and_resolve(
        &mut state,
        gain(Value::Extended(ExtendedValue::Domain)),
        vec![],
    )
    .unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 3);
}

#[test]
fn a_domain_value_multiplies_through_times() {
    let mut state = game();
    permanent(&mut state, ALICE, "Steam Vents");
    let doubled = Value::Extended(ExtendedValue::Times {
        factor: FACTOR,
        value: Box::new(Value::Extended(ExtendedValue::Domain)),
    });

    cast_and_resolve(&mut state, gain(doubled), vec![]).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + 4);
}
