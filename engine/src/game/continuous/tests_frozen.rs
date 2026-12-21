use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

use super::{
    while_frozen, AffectedFilter, AffectedSelector, Layer, Modification, StaticContinuous,
};
use crate::game::ability::StaticAbility;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::ControllerFilter;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BASE: (Option<i32>, Option<i32>) = (Some(2), Some(2));
const PUMPED: (Option<i32>, Option<i32>) = (Some(3), Some(3));

/// "Creatures you control get +1/+1."
fn anthem() -> CardDefinition {
    let anthem = StaticContinuous {
        layer: Layer::PowerToughnessC,
        affected: AffectedSelector::Filter(AffectedFilter {
            controller: ControllerFilter::You,
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
            excluded_supertypes: vec![],
            exclude_source: false,
        }),
        modification: Modification::ModifyPT {
            power: 1,
            toughness: 1,
        },
        condition: None,
    };
    let mut definition = CardDefinition {
        name: "Test Anthem".into(),
        card_types: vec![CardType::Enchantment],
        ..Default::default()
    };
    definition.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![StaticAbility::from(anthem)])]);
    definition
}

/// A game with a 2/2 of Alice's and Alice's anthem, and both their ids.
fn pumped_game() -> (GameState, ObjectId, ObjectId) {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    let anthem = add_object(&mut state, ALICE, anthem());
    state.move_object(anthem, ZoneType::Battlefield);
    (state, creature, anthem)
}

fn power_toughness(state: &GameState, object_id: ObjectId) -> (Option<i32>, Option<i32>) {
    let card = state
        .effective_card(object_id)
        .expect("the object is in the game");
    (card.power, card.toughness)
}

#[test]
fn a_frozen_state_reads_the_same_characteristics() {
    let (state, creature, _) = pumped_game();
    let frozen = while_frozen(&state, || {
        [
            power_toughness(&state, creature),
            power_toughness(&state, creature),
        ]
    });
    assert_eq!(frozen, [PUMPED, PUMPED]);
    assert_eq!(power_toughness(&state, creature), PUMPED);
}

#[test]
fn a_copy_changed_inside_the_scope_reads_its_own_effects() {
    let (state, creature, anthem) = pumped_game();
    let (original, changed) = while_frozen(&state, || {
        let before = power_toughness(&state, creature);
        let mut copy = state.clone();
        copy.battlefield.remove(&anthem);
        (before, power_toughness(&copy, creature))
    });
    assert_eq!(original, PUMPED);
    assert_eq!(changed, BASE);
}

#[test]
fn an_inner_scope_gives_the_outer_scope_back() {
    let (state, creature, anthem) = pumped_game();
    let mut other = state.clone();
    other.battlefield.remove(&anthem);
    let reads = while_frozen(&state, || {
        let first = power_toughness(&state, creature);
        let inner = while_frozen(&other, || power_toughness(&other, creature));
        [first, inner, power_toughness(&state, creature)]
    });
    assert_eq!(reads, [PUMPED, BASE, PUMPED]);
}

#[test]
fn a_panic_inside_the_scope_ends_it() {
    let (mut state, creature, anthem) = pumped_game();
    let unwound = catch_unwind(AssertUnwindSafe(|| {
        while_frozen(&state, || {
            power_toughness(&state, creature);
            panic!("the reader fails");
        })
    }));
    assert!(unwound.is_err());
    state.battlefield.remove(&anthem);
    assert_eq!(power_toughness(&state, creature), BASE);
}
