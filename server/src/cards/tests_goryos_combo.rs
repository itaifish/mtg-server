//! The lines the Esper Goryo's deck is built around: Goryo's Vengeance on
//! Atraxa or Griselbrand, and Ephemerate on the returned creature or on an
//! evoked Solitude.

use super::tests_control_support::choose_objects;
use super::tests_goryos_support::{
    answer_choosing, on_battlefield, settle_choosing, stock_library, ATRAXA, BEARS, EPHEMERATE,
    GORYOS, GORYOS_MANA, GRISELBRAND, SOLITUDE,
};
use super::tests_support::{
    add_mana, cast, game, go_to_end_step, graveyard, hand, in_graveyard, in_hand, life, object,
    permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::stack::StackEntryKind;

const STARTING_LIFE: i32 = 20;
const EPHEMERATE_MANA: u32 = 1;
const EVOKE: CastWay = CastWay::Alternative(0);
const BEARS_POWER: i32 = 2;
const GRISELBRAND_ABILITY: usize = 0;
const GRISELBRAND_LIFE: i32 = 7;
const GRISELBRAND_DRAW: usize = 7;
const RIDDLER_EXTRA_DRAW: usize = 1;
const CONSIGN_MANA: u32 = 1;
const NO_REPLICATE: u32 = 0;
/// Each Atraxa reveal of an all-Island library keeps one Island.
const ISLAND_PER_REVEAL: usize = 1;
const EXILED_BEARS: i32 = 2;
const EPHEMERATE_IN_HAND: usize = 1;
/// One reveal as Goryo's Vengeance returns Atraxa, one as Ephemerate does.
const ATRAXA_REVEALS: usize = 2;

/// CR 603.7c: the delayed trigger exiles the object Goryo's Vengeance
/// returned. Ephemerate returns a new object (CR 400.7), so the end step
/// leaves it, and the new Atraxa reveals again.
#[test]
fn ephemerate_keeps_a_reanimated_atraxa_past_the_end_step_and_it_reveals_again() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    stock_library(&mut state, BOB);
    let atraxa = in_graveyard(&mut state, ALICE, ATRAXA);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    let ephemerate = in_hand(&mut state, ALICE, EPHEMERATE);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);
    add_mana(&mut state, ALICE, ManaType::White, EPHEMERATE_MANA);

    cast(&mut state, ALICE, goryos, vec![object(atraxa)]).unwrap();
    settle_choosing(&mut state, None);
    assert!(on_battlefield(&state, atraxa));
    assert!(state.has_effective_keyword(atraxa, &Keyword::Haste));
    assert!(hand(&state, ALICE).contains(&ephemerate));
    assert_eq!(
        hand(&state, ALICE).len(),
        EPHEMERATE_IN_HAND + ISLAND_PER_REVEAL
    );

    cast(&mut state, ALICE, ephemerate, vec![object(atraxa)]).unwrap();
    settle_choosing(&mut state, None);
    assert!(on_battlefield(&state, atraxa));
    assert!(!state.has_effective_keyword(atraxa, &Keyword::Haste));
    assert_eq!(
        hand(&state, ALICE).len(),
        ATRAXA_REVEALS * ISLAND_PER_REVEAL
    );
    assert!(state.exile.contains(&ephemerate), "rebound exiles it");

    go_to_end_step(&mut state);
    settle_choosing(&mut state, None);
    assert!(on_battlefield(&state, atraxa));
}

#[test]
fn a_reanimated_atraxa_is_exiled_at_the_end_step_without_ephemerate() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    let atraxa = in_graveyard(&mut state, ALICE, ATRAXA);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);

    cast(&mut state, ALICE, goryos, vec![object(atraxa)]).unwrap();
    settle_choosing(&mut state, None);
    assert_eq!(hand(&state, ALICE).len(), ISLAND_PER_REVEAL);

    go_to_end_step(&mut state);
    settle_choosing(&mut state, None);
    assert!(state.exile.contains(&atraxa));
    assert_eq!(graveyard(&state, ALICE), vec![goryos]);
}

/// CR 701.6a: Consign to Memory counters the delayed trigger, so nothing
/// exiles the creature.
#[test]
fn consign_to_memory_on_the_end_step_trigger_keeps_the_reanimated_creature() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    let griselbrand = in_graveyard(&mut state, ALICE, GRISELBRAND);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    let consign = in_hand(&mut state, ALICE, "Consign to Memory");
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    settle_choosing(&mut state, None);

    go_to_end_step(&mut state);
    let trigger = state
        .stack
        .entries()
        .iter()
        .find(|entry| {
            matches!(
                entry.kind,
                StackEntryKind::Ability {
                    triggered: true,
                    ..
                }
            )
        })
        .map(|entry| entry.id)
        .expect("the exile trigger is on the stack");
    add_mana(&mut state, ALICE, ManaType::Blue, CONSIGN_MANA);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: consign,
            targets: Some(vec![object(trigger)]),
            replicate: Some(NO_REPLICATE),
            ..Default::default()
        },
    )
    .unwrap();
    settle_choosing(&mut state, None);

    assert!(on_battlefield(&state, griselbrand));
}

/// Quantum Riddler's replacement adds one card to Griselbrand's seven when
/// the hand holds one card or fewer.
#[test]
fn a_reanimated_griselbrand_draws_eight_beside_quantum_riddler_with_an_empty_hand() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    permanent(&mut state, ALICE, "Quantum Riddler");
    let griselbrand = in_graveyard(&mut state, ALICE, GRISELBRAND);
    let goryos = in_hand(&mut state, ALICE, GORYOS);
    add_mana(&mut state, ALICE, ManaType::Black, GORYOS_MANA);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    settle_choosing(&mut state, None);
    assert!(hand(&state, ALICE).is_empty());

    activate_ability(
        &mut state,
        ALICE,
        griselbrand,
        GRISELBRAND_ABILITY,
        vec![],
        &[],
    )
    .unwrap();
    settle_choosing(&mut state, None);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - GRISELBRAND_LIFE);
    assert_eq!(
        hand(&state, ALICE).len(),
        GRISELBRAND_DRAW + RIDDLER_EXTRA_DRAW
    );
}

/// Ephemerate in response to the evoke sacrifice trigger. The first enters
/// trigger still exiles its target. The Solitude that returns is a new
/// object, so the sacrifice trigger does nothing, and the new enters
/// trigger exiles a second creature (CR 400.7, 702.74a).
#[test]
fn ephemerate_on_an_evoked_solitude_keeps_it_and_exiles_two_creatures() {
    let mut state = game();
    stock_library(&mut state, ALICE);
    let first = permanent(&mut state, BOB, BEARS);
    let second = permanent(&mut state, BOB, BEARS);
    let solitude = in_hand(&mut state, ALICE, SOLITUDE);
    let pitched = in_hand(&mut state, ALICE, SOLITUDE);
    let ephemerate = in_hand(&mut state, ALICE, EPHEMERATE);
    add_mana(&mut state, ALICE, ManaType::White, EPHEMERATE_MANA);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: solitude,
            targets: Some(vec![]),
            way: Some(EVOKE),
            ..Default::default()
        },
    )
    .unwrap();
    choose_objects(&mut state, ALICE, &[pitched]);
    resolve(&mut state);
    answer_choosing(&mut state, Some(first));
    assert!(on_battlefield(&state, solitude));

    cast(&mut state, ALICE, ephemerate, vec![object(solitude)]).unwrap();
    settle_choosing(&mut state, Some(second));

    assert!(on_battlefield(&state, solitude));
    assert!(state.exile.contains(&first));
    assert!(state.exile.contains(&second));
    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE + EXILED_BEARS * BEARS_POWER
    );
}
