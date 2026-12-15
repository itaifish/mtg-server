use std::collections::HashMap;

use super::{activate_ability, LOYALTY_ALREADY_ACTIVATED};
use crate::engine::actions::tests_support::{
    assert_illegal, main_phase_game, on_battlefield, pass_all, ALICE,
};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId, PlayerId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const STARTING_LOYALTY: u32 = 3;
const LOYALTY_GAINED: i32 = 1;
const LIFE_GAINED: u32 = 1;
const FIRST_ABILITY: usize = 0;

fn planeswalker(state: &mut GameState) -> ObjectId {
    let definition = CardDefinition {
        name: "Test Walker".into(),
        card_types: vec![CardType::Planeswalker],
        loyalty: Some(STARTING_LOYALTY),
        abilities: Abilities {
            activated: HashMap::from([(
                ZoneType::Battlefield,
                vec![ActivatedAbility::loyalty(
                    LOYALTY_GAINED,
                    Effect::GainLife {
                        amount: Value::Constant(LIFE_GAINED),
                        player: PlayerSpec::Controller,
                    },
                )],
            )]),
            ..Default::default()
        },
        ..Default::default()
    };
    on_battlefield(state, ALICE, definition)
}

fn activate_and_resolve(state: &mut GameState, id: ObjectId) {
    activate_ability(state, ALICE, id, FIRST_ABILITY, vec![], &[]).unwrap();
    pass_all(state).unwrap();
}

// CR 400.7, 606.3
#[test]
fn a_planeswalker_that_left_and_returned_can_activate_again() {
    let mut state = main_phase_game();
    let walker = planeswalker(&mut state);
    activate_and_resolve(&mut state, walker);

    state.move_object(walker, ZoneType::Exile);
    state.move_onto_battlefield(walker, &PlayerId::from(ALICE));

    assert!(activate_ability(&mut state, ALICE, walker, FIRST_ABILITY, vec![], &[]).is_ok());
}

#[test]
fn a_planeswalker_that_stayed_cannot_activate_again() {
    let mut state = main_phase_game();
    let walker = planeswalker(&mut state);
    activate_and_resolve(&mut state, walker);

    assert_illegal(
        activate_ability(&mut state, ALICE, walker, FIRST_ABILITY, vec![], &[]),
        LOYALTY_ALREADY_ACTIVATED,
    );
}
