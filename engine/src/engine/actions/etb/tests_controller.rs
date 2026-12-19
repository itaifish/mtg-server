use super::enter_battlefield_under;
use crate::cards::card_by_name;
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::{
    creature, main_phase_game, on_battlefield, pass_all, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_object;
use crate::game::state::{AttackTarget, AttackerInfo, GameState};
use crate::game::zone::ZoneType;

const RAGAVAN: &str = "Ragavan, Nimble Pilferer";

fn controller(state: &GameState, object_id: ObjectId) -> &str {
    state.objects[&object_id].controller()
}

fn pass_until(state: &mut GameState, phase: Phase) {
    while state.phase != phase {
        pass_all(state).unwrap();
    }
}

fn cast(state: &mut GameState, player_id: &str, object_id: ObjectId) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
}

/// Ragavan hits Bob and exiles the top card of his library, which Alice may
/// cast this turn.
fn ragavan_exiles_bobs_card(state: &mut GameState, top: ObjectId) {
    let ragavan = on_battlefield(state, ALICE, card_by_name(RAGAVAN).unwrap().clone());
    state.objects.get_mut(&ragavan).unwrap().summoning_sick = false;
    state.player_zones.get_mut(BOB).unwrap().library.push(top);

    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attack = AttackerInfo {
        object_id: ragavan,
        target: AttackTarget::Player(BOB.into()),
    };
    declare_attackers(state, ALICE, vec![attack]).unwrap();
    pass_until(state, Phase::Combat(CombatStep::DeclareBlockers));
    declare_blockers(state, BOB, vec![]).unwrap();
    pass_until(state, Phase::Combat(CombatStep::CombatDamage));
    pass_all(state).unwrap();
    assert!(state.exile.contains(&top));
    pass_until(state, Phase::PostcombatMain);
}

#[test]
fn a_permanent_spell_cast_from_an_opponents_library_enters_under_the_caster() {
    let mut state = main_phase_game();
    let stolen = add_object(&mut state, BOB, creature(2, 2));
    ragavan_exiles_bobs_card(&mut state, stolen);

    cast(&mut state, ALICE, stolen).unwrap();
    // CR 110.2, 601.2a: the spell is Alice's.
    assert_eq!(controller(&state, stolen), ALICE);
    pass_all(&mut state).unwrap();

    // CR 608.3a
    assert!(state.battlefield.contains(&stolen));
    assert_eq!(controller(&state, stolen), ALICE);
    assert_eq!(state.objects[&stolen].owner, BOB);
}

#[test]
fn a_permanent_goes_back_to_its_owner_when_it_leaves_the_battlefield() {
    let mut state = main_phase_game();
    let stolen = add_object(&mut state, BOB, creature(2, 2));
    ragavan_exiles_bobs_card(&mut state, stolen);
    cast(&mut state, ALICE, stolen).unwrap();
    pass_all(&mut state).unwrap();

    state.move_object(stolen, ZoneType::Hand);

    // CR 400.3, 108.4a
    assert!(state.player_zones[BOB].hand.contains(&stolen));
    assert_eq!(controller(&state, stolen), BOB);
}

#[test]
fn an_effect_puts_an_opponents_card_onto_the_battlefield_under_its_controller() {
    let mut state = main_phase_game();
    let target = add_object(&mut state, BOB, creature(3, 3));
    state.move_object(target, ZoneType::Graveyard);

    enter_battlefield_under(&mut state, target, ALICE, None).unwrap();

    // CR 110.2a
    assert!(state.battlefield.contains(&target));
    assert_eq!(controller(&state, target), ALICE);
}

#[test]
fn a_card_put_onto_the_battlefield_without_a_controller_enters_under_its_owner() {
    let mut state = main_phase_game();
    let card = add_object(&mut state, BOB, creature(3, 3));
    state.objects.get_mut(&card).unwrap().controller = Some(ALICE.into());

    state.move_object(card, ZoneType::Battlefield);

    assert_eq!(controller(&state, card), BOB);
}
