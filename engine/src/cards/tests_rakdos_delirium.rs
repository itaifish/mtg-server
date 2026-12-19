use super::tests_affinity_support::{cast_way, is_on_battlefield};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    object, permanent, player, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::cast::INVALID_COST_OBJECTS;
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, GameState};

const ESCAPE: CastWay = CastWay::Alternative(0);
const FETCH_ABILITY: usize = 0;
/// Land, instant, artifact and creature: four card types in three cards.
const FOUR_TYPES: [&str; 3] = ["Swamp", "Lightning Bolt", "Arcbound Ravager"];

fn four_types_in_graveyard(state: &mut GameState) -> Vec<ObjectId> {
    FOUR_TYPES
        .iter()
        .map(|name| in_graveyard(state, ALICE, name))
        .collect()
}

fn minus_counters(state: &GameState, object_id: ObjectId) -> u32 {
    state.objects[&object_id].counter_count(&CounterType::minus_one_minus_one())
}

fn escape(state: &mut GameState, goyf: ObjectId, exiled: Vec<ObjectId>) -> CastRequest {
    add_mana(state, ALICE, ManaType::Black, 3);
    CastRequest {
        object_id: goyf,
        targets: Some(vec![]),
        way: Some(ESCAPE),
        cost_objects: Some(exiled),
        ..Default::default()
    }
}

#[test]
fn nethergoyf_counts_the_card_types_in_its_controllers_graveyard() {
    let mut state = game();
    let goyf = permanent(&mut state, ALICE, "Nethergoyf");
    assert_eq!(power_toughness(&state, goyf), (0, 1));

    in_graveyard(&mut state, ALICE, "Swamp");
    in_graveyard(&mut state, ALICE, "Swamp");
    assert_eq!(power_toughness(&state, goyf), (1, 2));
    in_graveyard(&mut state, BOB, "Lightning Bolt");
    assert_eq!(power_toughness(&state, goyf), (1, 2));

    // CR 205.2a: an artifact creature card adds two card types.
    in_graveyard(&mut state, ALICE, "Arcbound Ravager");
    assert_eq!(power_toughness(&state, goyf), (3, 4));
}

#[test]
fn nethergoyf_escapes_by_exiling_cards_with_four_card_types() {
    let mut state = game();
    let goyf = in_graveyard(&mut state, ALICE, "Nethergoyf");
    let exiled = four_types_in_graveyard(&mut state);

    let request = escape(&mut state, goyf, exiled.clone());
    cast_spell_with(&mut state, ALICE, request).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, goyf));
    assert!(exiled.iter().all(|card| state.exile.contains(card)));
    assert_eq!(power_toughness(&state, goyf), (0, 1));
}

#[test]
fn nethergoyf_cannot_escape_with_three_card_types() {
    let mut state = game();
    let goyf = in_graveyard(&mut state, ALICE, "Nethergoyf");
    let swamp = in_graveyard(&mut state, ALICE, "Swamp");
    let bolt = in_graveyard(&mut state, ALICE, "Lightning Bolt");
    let bauble = in_graveyard(&mut state, ALICE, "Mishra's Bauble");
    in_graveyard(&mut state, ALICE, "Goblin Piker");

    let request = escape(&mut state, goyf, vec![swamp, bolt, bauble]);
    assert_illegal(
        cast_spell_with(&mut state, ALICE, request),
        INVALID_COST_OBJECTS,
    );
}

#[test]
fn nethergoyf_escape_is_offered_only_when_the_graveyard_has_four_other_types() {
    let mut state = game();
    let goyf = in_graveyard(&mut state, ALICE, "Nethergoyf");
    in_graveyard(&mut state, ALICE, "Swamp");
    in_graveyard(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    let offered = |state: &GameState| {
        for_player(state, ALICE).iter().any(
            |action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == goyf),
        )
    };
    assert!(!offered(&state));

    in_graveyard(&mut state, ALICE, "Arcbound Ravager");
    assert!(offered(&state));
}

#[test]
fn nethergoyf_escape_asks_for_the_cards_to_exile() {
    let mut state = game();
    let goyf = in_graveyard(&mut state, ALICE, "Nethergoyf");
    let exiled = four_types_in_graveyard(&mut state);
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    cast_way(&mut state, ALICE, goyf, ESCAPE, vec![]);
    let chosen = exiled.iter().copied().map(object).collect();
    answer(&mut state, ALICE, DecisionAnswer::Objects(chosen));
    resolve(&mut state);

    assert!(is_on_battlefield(&state, goyf));
}

#[test]
fn dark_matter_manipulator_mills_three_and_grows_with_seven_cards() {
    let mut state = game();
    let manipulator = in_hand(&mut state, ALICE, "Dark Matter Manipulator");
    in_library(&mut state, ALICE, &["Swamp"; 5]);
    for _ in 0..3 {
        in_graveyard(&mut state, ALICE, "Lightning Bolt");
    }
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, manipulator, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(graveyard(&state, ALICE).len(), 6);
    assert_eq!(power_toughness(&state, manipulator), (1, 2));

    in_graveyard(&mut state, ALICE, "Lightning Bolt");
    assert_eq!(power_toughness(&state, manipulator), (3, 2));
    for _ in 0..7 {
        in_graveyard(&mut state, ALICE, "Lightning Bolt");
    }
    assert_eq!(power_toughness(&state, manipulator), (5, 2));
}

#[test]
fn moonshadow_enters_as_a_one_one_with_six_counters() {
    let mut state = game();
    let moonshadow = in_hand(&mut state, ALICE, "Moonshadow");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, moonshadow, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(minus_counters(&state, moonshadow), 6);
    assert_eq!(power_toughness(&state, moonshadow), (1, 1));
}

// A sacrificed fetch land is one permanent card put into the graveyard.
#[test]
fn moonshadow_loses_a_counter_when_a_land_goes_to_the_graveyard() {
    let mut state = game();
    let moonshadow = in_hand(&mut state, ALICE, "Moonshadow");
    let mire = permanent(&mut state, ALICE, "Bloodstained Mire");
    in_library(&mut state, ALICE, &["Swamp"]);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    cast(&mut state, ALICE, moonshadow, vec![]).unwrap();
    resolve(&mut state);

    activate_ability(&mut state, ALICE, mire, FETCH_ABILITY, vec![], &[]).unwrap();
    settle(&mut state);

    assert_eq!(minus_counters(&state, moonshadow), 5);
    assert_eq!(power_toughness(&state, moonshadow), (2, 2));
}

// "One or more": three milled lands remove one counter, and an instant
// removes none.
#[test]
fn moonshadow_loses_one_counter_for_one_batch_of_permanent_cards() {
    let mut state = game();
    let moonshadow = in_hand(&mut state, ALICE, "Moonshadow");
    let manipulator = in_hand(&mut state, ALICE, "Dark Matter Manipulator");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    in_library(&mut state, ALICE, &["Swamp"; 3]);
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    cast(&mut state, ALICE, moonshadow, vec![]).unwrap();
    resolve(&mut state);

    cast(&mut state, ALICE, manipulator, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(minus_counters(&state, moonshadow), 5);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    settle(&mut state);
    assert_eq!(minus_counters(&state, moonshadow), 5);
}

#[test]
fn fear_of_missing_out_discards_then_draws_as_it_enters() {
    let mut state = game();
    let fear = in_hand(&mut state, ALICE, "Fear of Missing Out");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let top = in_library(&mut state, ALICE, &["Swamp"])[0];
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, fear, vec![]).unwrap();
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![bolt]);
    assert_eq!(hand(&state, ALICE), vec![top]);
}

fn attack_again(state: &mut GameState, attackers: &[ObjectId]) -> Result<(), String> {
    let attackers = attackers
        .iter()
        .map(|object_id| AttackerInfo {
            object_id: *object_id,
            target: AttackTarget::Player(BOB.into()),
        })
        .collect();
    declare_attackers(state, ALICE, attackers).map_err(|error| format!("{error:?}"))
}

/// Both players pass until the game reaches `phase`. Bob declares no
/// blockers.
fn pass_to(state: &mut GameState, phase: Phase) {
    while state.phase != phase {
        let waits_for_blockers = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.blockers_declared && !combat.attackers.is_empty());
        if waits_for_blockers {
            declare_blockers(state, BOB, vec![]).unwrap();
        }
        resolve(state);
    }
}

// CR 500.8: the additional combat phase starts after the combat phase in
// which the ability resolved.
#[test]
fn fear_of_missing_out_with_delirium_untaps_a_creature_and_adds_a_combat_phase() {
    let mut state = game();
    let fear = permanent(&mut state, ALICE, "Fear of Missing Out");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    four_types_in_graveyard(&mut state);

    attack_bob(&mut state, &[fear, piker]);
    assert!(state.objects[&piker].tapped);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(piker)]),
    );
    resolve(&mut state);
    assert!(!state.objects[&piker].tapped);
    assert!(state.objects[&fear].tapped);

    pass_to(&mut state, Phase::Combat(CombatStep::EndOfCombat));
    pass_to(&mut state, Phase::Combat(CombatStep::DeclareAttackers));
    assert_eq!(state.get_player(BOB).unwrap().life_total, 16);

    // Fear of Missing Out stayed tapped, and the second combat has no
    // third one behind it.
    attack_again(&mut state, &[piker]).unwrap();
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    pass_to(&mut state, Phase::PostcombatMain);
    assert_eq!(state.get_player(BOB).unwrap().life_total, 14);
}

#[test]
fn fear_of_missing_out_without_delirium_does_not_trigger() {
    let mut state = game();
    let fear = permanent(&mut state, ALICE, "Fear of Missing Out");
    in_graveyard(&mut state, ALICE, "Swamp");

    attack_bob(&mut state, &[fear]);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    pass_to(&mut state, Phase::PostcombatMain);
}
