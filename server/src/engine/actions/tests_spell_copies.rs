use super::tests_support::{
    in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE, BOB,
};
use super::{cast_spell_with, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

const REPLICATES: u32 = 1;

fn copies(state: &GameState) -> Vec<ObjectId> {
    state
        .objects
        .values()
        .filter(|card| card.is_copy)
        .map(|card| card.id)
        .collect()
}

fn cast_spree(state: &mut GameState, target: ObjectId) -> ObjectId {
    let spree = in_hand(state, ALICE, registered("Shattering Spree"));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, 2);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: spree,
            targets: Some(vec![SpellTarget::Object(target)]),
            replicate: Some(REPLICATES),
            ..Default::default()
        },
    )
    .unwrap();
    spree
}

// CR 707.10: a copy is not cast, so it is not counted as a spell cast this
// turn.
#[test]
fn a_replicate_copy_is_not_cast() {
    let mut state = main_phase_game();
    let artifact = on_battlefield(&mut state, BOB, registered("Mind Stone"));
    cast_spree(&mut state, artifact);
    pass_all(&mut state).unwrap();

    assert_eq!(copies(&state).len(), 1);
    assert_eq!(state.spells_cast_this_turn(ALICE), 1);
}

// CR 707.10c: the copy may keep the target of the original.
#[test]
fn a_copy_that_keeps_its_target_resolves_and_ceases_to_exist() {
    let mut state = main_phase_game();
    let artifact = on_battlefield(&mut state, BOB, registered("Mind Stone"));
    cast_spree(&mut state, artifact);
    pass_all(&mut state).unwrap();
    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(artifact)]),
    )
    .unwrap();
    pass_all(&mut state).unwrap();

    assert!(state.player_zones[BOB].graveyard.contains(&artifact));
    assert!(copies(&state).is_empty());
    assert!(state.player_zones[ALICE]
        .graveyard
        .iter()
        .all(|card| !state.objects[card].is_copy));
}
