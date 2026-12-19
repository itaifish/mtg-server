//! CR 603.4, 702.74a: evoked Wistfulness checks "if {G}{G} was spent" and
//! "if {U}{U} was spent" as its abilities trigger, so the sacrifice
//! resolving first does not turn them off.

use super::tests_affinity_support::paid;
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_hand, in_library, object, permanent, resolve,
    ALICE, BOB,
};
use crate::engine::actions::tests_support::keep_trigger_order;
use crate::engine::actions::{cast_spell_with, check_state_and_triggers};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

/// The first alternative cost of Wistfulness, its evoke cost.
const EVOKE: CastWay = CastWay::Alternative(0);
const EVOKE_MANA: usize = 2;
/// Draw two cards, then discard one.
const LOOT_GAIN: usize = 1;
/// The enters ability of the color spent, and the evoke sacrifice.
const TRIGGERS_WITH_ONE_COLOR: usize = 2;

#[derive(Clone, Copy, PartialEq)]
enum Order {
    SacrificeFirst,
    EntersAbilitiesFirst,
}

/// Evokes Wistfulness with mana of one color and puts its triggers on the
/// stack. The sacrifice is on top unless `order` says otherwise.
fn evoke_wistfulness(state: &mut GameState, mana: ManaType, order: Order) -> ObjectId {
    let wistfulness = in_hand(state, ALICE, "Wistfulness");
    add_mana(state, ALICE, mana, EVOKE_MANA as u32);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: wistfulness,
            targets: Some(vec![]),
            way: Some(EVOKE),
            payment: Some(vec![paid(mana, 1); EVOKE_MANA]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    check_state_and_triggers(state);
    keep_trigger_order(state);
    assert_eq!(state.stack.len(), TRIGGERS_WITH_ONE_COLOR);
    if order == Order::EntersAbilitiesFirst {
        let top = state.stack.pop().unwrap();
        let below = state.stack.pop().unwrap();
        state.stack.push(top);
        state.stack.push(below);
    }
    wistfulness
}

fn resolve_everything(state: &mut GameState) {
    while !state.stack.is_empty() || state.pending_decision.is_some() {
        if state.pending_decision.is_some() {
            let first = hand(state, ALICE).into_iter().map(object).take(1).collect();
            answer(state, ALICE, DecisionAnswer::Objects(first));
        } else {
            resolve(state);
        }
        check_state_and_triggers(state);
    }
}

fn green_evoke_exiles_the_artifact(order: Order) {
    let mut state = game();
    let artifact = permanent(&mut state, BOB, "Amulet of Vigor");
    let wistfulness = evoke_wistfulness(&mut state, ManaType::Green, order);

    resolve_everything(&mut state);

    assert!(state.exile.contains(&artifact));
    assert!(graveyard(&state, ALICE).contains(&wistfulness));
}

fn blue_evoke_draws_two_and_discards_one(order: Order) {
    let mut state = game();
    in_library(&mut state, ALICE, &["Island", "Island", "Island"]);
    let artifact = permanent(&mut state, BOB, "Amulet of Vigor");
    let wistfulness = evoke_wistfulness(&mut state, ManaType::Blue, order);
    let hand_before = hand(&state, ALICE).len();

    resolve_everything(&mut state);

    assert_eq!(hand(&state, ALICE).len(), hand_before + LOOT_GAIN);
    assert!(
        state.battlefield.contains(&artifact),
        "no {{G}} was spent, so nothing is exiled"
    );
    assert!(graveyard(&state, ALICE).contains(&wistfulness));
}

#[test]
fn green_evoke_exiles_the_artifact_when_the_sacrifice_resolves_first() {
    green_evoke_exiles_the_artifact(Order::SacrificeFirst);
}

#[test]
fn green_evoke_exiles_the_artifact_when_the_exile_resolves_first() {
    green_evoke_exiles_the_artifact(Order::EntersAbilitiesFirst);
}

#[test]
fn blue_evoke_loots_when_the_sacrifice_resolves_first() {
    blue_evoke_draws_two_and_discards_one(Order::SacrificeFirst);
}

#[test]
fn blue_evoke_loots_when_the_loot_resolves_first() {
    blue_evoke_draws_two_and_discards_one(Order::EntersAbilitiesFirst);
}

#[test]
fn removing_wistfulness_in_response_keeps_the_exile() {
    let mut state = game();
    let artifact = permanent(&mut state, BOB, "Amulet of Vigor");
    let wistfulness = evoke_wistfulness(&mut state, ManaType::Green, Order::EntersAbilitiesFirst);
    state.move_object(wistfulness, ZoneType::Graveyard);

    resolve_everything(&mut state);

    assert!(state.exile.contains(&artifact));
}
