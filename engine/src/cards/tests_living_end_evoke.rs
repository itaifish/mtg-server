use super::tests_affinity_support::paid;
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_graveyard, in_hand, in_library, object, resolve,
    ALICE, BOB,
};
use crate::engine::actions::tests_support::keep_trigger_order;
use crate::engine::actions::{cast_spell_with, check_state_and_triggers};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

/// The first alternative cost of each card, its evoke cost.
const EVOKE: CastWay = CastWay::Alternative(0);
/// "Draw two cards, then discard a card."
const LOOT_GAIN: usize = 1;

fn settle(state: &mut GameState) {
    check_state_and_triggers(state);
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        resolve(state);
        check_state_and_triggers(state);
    }
}

// CR 702.74a
#[test]
fn endurance_is_evoked_by_exiling_a_green_card_and_is_sacrificed() {
    let mut state = game();
    let endurance = in_hand(&mut state, ALICE, "Endurance");
    let pitched = in_hand(&mut state, ALICE, "Generous Ent");
    in_graveyard(&mut state, BOB, "Grizzly Bears");
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: endurance,
            targets: Some(vec![]),
            way: Some(EVOKE),
            ..Default::default()
        },
    )
    .unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(pitched)]),
    );
    assert!(state.exile.contains(&pitched));
    resolve(&mut state);
    keep_trigger_order(&mut state);
    settle(&mut state);
    if state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
        settle(&mut state);
    }

    assert!(graveyard(&state, ALICE).contains(&endurance));
}

#[test]
fn wistfulness_is_evoked_for_two_hybrid_mana_and_is_sacrificed() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Island", "Island"]);
    let wistfulness = in_hand(&mut state, ALICE, "Wistfulness");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wistfulness,
            targets: Some(vec![]),
            way: Some(EVOKE),
            payment: Some(vec![paid(ManaType::Blue, 1), paid(ManaType::Blue, 1)]),
            ..Default::default()
        },
    )
    .unwrap();
    let hand_before = hand(&state, ALICE).len();
    resolve(&mut state);
    keep_trigger_order(&mut state);
    while state.pending_decision.is_some() || !state.stack.is_empty() {
        if state.pending_decision.is_some() {
            let first = hand(&state, ALICE)
                .into_iter()
                .map(object)
                .take(1)
                .collect();
            answer(&mut state, ALICE, DecisionAnswer::Objects(first));
        } else {
            resolve(&mut state);
        }
        check_state_and_triggers(&mut state);
    }

    assert!(graveyard(&state, ALICE).contains(&wistfulness));
    assert_eq!(
        hand(&state, ALICE).len(),
        hand_before + LOOT_GAIN,
        "{{U}}{{U}} was spent, so it draws two and discards one"
    );
}
