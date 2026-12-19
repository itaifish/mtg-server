use serde_json::json;

use super::resolution_targets;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{main_phase_game, pass_all, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, resolve_choice};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::tests_helper::{add_creature, add_to_hand};
use crate::game::state::{DecisionAnswer, GameState};

fn add_colored_mana(state: &mut GameState, player_id: &str, mana: ManaType, amount: u32) {
    state
        .get_player_mut(player_id)
        .unwrap()
        .mana_pool
        .add(mana, amount);
}

fn cast_at(state: &mut GameState, player_id: &str, spell: u64, target: u64) {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id: spell,
            targets: Some(vec![SpellTarget::Object(target)]),
            ..Default::default()
        },
    )
    .unwrap();
}

fn resolve_all(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        pass_all(state).unwrap();
    }
}

#[test]
fn a_bolt_does_not_hit_a_creature_that_flickered_in_response() {
    let mut state = main_phase_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    let ephemerate = add_to_hand(&mut state, "Ephemerate", ALICE);
    add_colored_mana(&mut state, ALICE, ManaType::Red, 1);
    add_colored_mana(&mut state, ALICE, ManaType::White, 1);

    cast_at(&mut state, ALICE, bolt, bear);
    cast_at(&mut state, ALICE, ephemerate, bear);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].damage_marked, 0);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 20);
}

#[test]
fn a_targeted_trigger_does_not_hit_a_creature_that_flickered_in_response() {
    let mut state = main_phase_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    add_creature(&mut state, BOB, 1, 1);
    let wisp = add_to_hand(&mut state, "Flickerwisp", ALICE);
    let ephemerate = add_to_hand(&mut state, "Ephemerate", ALICE);
    add_colored_mana(&mut state, ALICE, ManaType::White, 4);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wisp,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve_all(&mut state);
    assert!(state.pending_decision.is_some());
    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(bear)]),
    )
    .unwrap();
    cast_at(&mut state, ALICE, ephemerate, bear);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&bear));
    assert!(!state.exile.contains(&bear));
}

#[test]
fn a_stored_stack_entry_without_target_epochs_checks_no_timestamps() {
    let mut state = main_phase_game();
    let bear = add_creature(&mut state, BOB, 2, 2);
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    let entry: StackEntry = serde_json::from_value(json!({
        "kind": {"Spell": {"object_id": bolt}},
        "controller": ALICE,
        "targets": [{"Object": bear}],
        "mode_choices": [],
        "x": 0,
        "id": bolt,
    }))
    .unwrap();
    assert!(entry.target_epochs.is_empty());
    let effect = card_by_name("Lightning Bolt")
        .unwrap()
        .spell_effect
        .clone()
        .unwrap();

    let targets = resolution_targets(&state, &entry, &effect).unwrap();

    assert_eq!(targets, vec![Some(SpellTarget::Object(bear))]);
    assert!(matches!(entry.kind, StackEntryKind::Spell { .. }));
}
