use super::tests_blink_support::{advance_to_alice_upkeep, cast_way, resolve_all};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, in_hand, in_library, object, permanent, resolve,
    ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const BEARS: &str = "Grizzly Bears";

fn exile_at_end_step(state: &mut GameState, target: ObjectId) -> (ObjectId, u64) {
    let wisp = in_hand(state, ALICE, "Flickerwisp");
    add_mana(state, ALICE, ManaType::White, 3);
    // The creature has no targets as a spell. It chooses the exile target
    // when its enters trigger goes on the stack (CR 603.3d).
    add_mana(state, ALICE, ManaType::White, 1);
    let lion = in_hand(state, ALICE, "Savannah Lions");
    cast(state, ALICE, lion, vec![]).unwrap();
    resolve_all(state);
    cast(state, ALICE, wisp, vec![]).unwrap();
    resolve_all(state);
    assert!(state.pending_decision.is_some());
    answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    resolve_all(state);
    (wisp, state.objects[&target].zone_timestamp)
}

#[test]
fn flickerwisp_exiles_another_permanent_and_returns_it_at_the_next_end_step() {
    let mut state = game();
    let target = permanent(&mut state, BOB, BEARS);
    let (_, old_timestamp) = exile_at_end_step(&mut state, target);
    super::tests_support::go_to_end_step(&mut state);
    resolve_all(&mut state);
    assert!(state.battlefield.contains(&target));
    assert!(state.exile.is_empty());
    assert_eq!(state.objects[&target].controller(), BOB);
    // CR 400.7: it is a new object, so it keeps nothing of the old one.
    assert_ne!(state.objects[&target].zone_timestamp, old_timestamp);
    assert_eq!(state.objects[&target].owner, BOB);
}

#[test]
fn ephemerate_returns_the_same_turn() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].controller(), ALICE);
}

#[test]
fn ephemerate_rebound_casts_from_exile_for_free_at_the_next_upkeep() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    in_library(&mut state, ALICE, &["Plains", "Plains"]);
    in_library(&mut state, BOB, &["Plains", "Plains"]);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    resolve_all(&mut state);
    // CR 702.88a: it was cast from hand, so it is exiled, not in the graveyard.
    assert!(state.exile.contains(&ephemerate));
    assert!(state.player_zones[ALICE].graveyard.is_empty());

    advance_to_alice_upkeep(&mut state);
    assert!(state.exile.contains(&ephemerate));
    assert_eq!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::YesNo
    );
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    // It is cast without paying its mana cost, and chooses its target.
    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseObjects { .. }
    ));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    assert!(state.stack.contains(&ephemerate));
    resolve_all(&mut state);
    // CR 702.88c: the second cast was from exile, so the card goes to the graveyard.
    assert!(state.player_zones[ALICE].graveyard.contains(&ephemerate));
    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].controller(), ALICE);
}

#[test]
fn a_rebound_cast_may_be_declined_and_the_card_stays_in_exile() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    in_library(&mut state, ALICE, &["Plains", "Plains"]);
    in_library(&mut state, BOB, &["Plains", "Plains"]);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    resolve_all(&mut state);

    advance_to_alice_upkeep(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    resolve_all(&mut state);
    assert!(state.exile.contains(&ephemerate));
}

#[test]
fn a_rebound_card_exiled_by_another_effect_cannot_be_cast_again() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    permanent(&mut state, ALICE, "Rest in Peace");
    in_library(&mut state, ALICE, &["Plains", "Plains"]);
    in_library(&mut state, BOB, &["Plains", "Plains"]);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    resolve_all(&mut state);
    assert!(state.exile.contains(&ephemerate));

    advance_to_alice_upkeep(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve_all(&mut state);

    // Rest in Peace puts it back in exile, but the free cast was spent.
    assert!(state.exile.contains(&ephemerate));
    assert!(!state.may_cast_free_from_exile(ALICE, ephemerate));
}

#[test]
fn ephemerate_goes_to_the_graveyard_when_it_was_not_cast_from_hand() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    resolve_all(&mut state);
    // Cast it again from exile with a one-off permission, as a rebound does.
    let epoch = state.object_epoch(ephemerate).unwrap();
    state.add_rule_effect(
        crate::game::continuous::RuleEffectKind::MayCastFree {
            object: epoch,
            player: ALICE.into(),
            mana_value_below: None,
        },
        crate::game::continuous::Duration::UntilEndOfTurn,
    );
    cast_way(
        &mut state,
        ALICE,
        ephemerate,
        CastWay::Normal,
        vec![object(bear)],
    );
    resolve_all(&mut state);
    assert!(state.player_zones[ALICE].graveyard.contains(&ephemerate));
}

#[test]
fn phelia_exiles_a_nonland_permanent_and_rewards_the_return_with_a_counter() {
    let mut state = game();
    let phelia = permanent(&mut state, ALICE, "Phelia, Exuberant Shepherd");
    let bear = permanent(&mut state, ALICE, BEARS);
    state.phase = crate::game::phases_and_steps::Phase::Combat(
        crate::game::phases_and_steps::CombatStep::DeclareAttackers,
    );
    attack_bob(&mut state, &[phelia]);
    assert!(state.pending_decision.is_some());
    resolve_all(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve_all(&mut state);
    assert!(state.exile.contains(&bear));
    super::tests_support::go_to_end_step(&mut state);
    resolve_all(&mut state);
    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].controller(), ALICE);
    // CR 400.7: it entered under the controller of the ability, so Phelia
    // gets the counter.
    assert_eq!(
        state.objects[&phelia].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
}

#[test]
fn phelia_gives_no_counter_when_the_permanent_returns_under_its_owner() {
    let mut state = game();
    let phelia = permanent(&mut state, ALICE, "Phelia, Exuberant Shepherd");
    let bear = permanent(&mut state, BOB, BEARS);
    state.phase = crate::game::phases_and_steps::Phase::Combat(
        crate::game::phases_and_steps::CombatStep::DeclareAttackers,
    );
    attack_bob(&mut state, &[phelia]);
    assert!(state.pending_decision.is_some());
    resolve_all(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve_all(&mut state);
    super::tests_support::go_to_end_step(&mut state);
    resolve_all(&mut state);
    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].controller(), BOB);
    assert_eq!(
        state.objects[&phelia].counter_count(&CounterType::plus_one_plus_one()),
        0
    );
}

#[test]
fn flickerwisp_cannot_target_itself() {
    let mut state = game();
    let wisp = in_hand(&mut state, ALICE, "Flickerwisp");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    let result = cast(&mut state, ALICE, wisp, vec![object(wisp)]);
    assert!(result.is_err());
}

#[test]
fn flicker_does_not_use_a_dead_target() {
    let mut state = game();
    let bear = permanent(&mut state, ALICE, BEARS);
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, ephemerate, vec![object(bear)]).unwrap();
    let ephemerate_on_stack = state.stack.entries()[0].id;
    // The bear dies in response, so the only target is illegal and the
    // spell does not resolve (CR 608.2b).
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, bolt, vec![object(bear)]).unwrap();
    resolve(&mut state);
    resolve_all(&mut state);
    let _ = ephemerate_on_stack;
    assert!(state.player_zones[ALICE].graveyard.contains(&ephemerate));
    assert!(!state.exile.contains(&ephemerate));
}

#[test]
fn exiled_cards_return_to_their_owners() {
    let mut state = game();
    let bear = permanent(&mut state, BOB, BEARS);
    let wisp = in_hand(&mut state, ALICE, "Flickerwisp");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    cast(&mut state, ALICE, wisp, vec![]).unwrap();
    resolve_all(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(bear)]),
        );
        resolve_all(&mut state);
    }
    super::tests_support::go_to_end_step(&mut state);
    assert_eq!(state.objects[&bear].controller(), BOB);
}
