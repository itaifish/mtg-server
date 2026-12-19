use super::*;
use crate::cards::card_by_name;
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{pass_all, ALICE, BOB};
use crate::game::counter::CounterType;
use crate::game::phases_and_steps::CombatStep;
use crate::game::state::tests_helper::add_object;
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer};

const REWARD_DESCRIPTION: &str = "Put a +1/+1 counter on the source.";

fn battlefield_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let card = add_object(state, owner, card_by_name(name).unwrap().clone());
    state.battlefield.insert(card);
    card
}

fn resolve_all(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        pass_all(state).unwrap();
    }
}

fn advance_to_end_step(state: &mut GameState) {
    while state.phase != Phase::Ending(EndingStep::End) {
        let waits_for_blockers = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.blockers_declared && !combat.attackers.is_empty());
        if waits_for_blockers {
            crate::engine::actions::combat::declare_blockers(state, BOB, vec![]).unwrap();
        }
        pass_all(state).unwrap();
    }
}

#[test]
fn phelia_puts_the_return_counter_in_the_same_resolution_when_the_card_asks_a_question() {
    let mut state = GameState::new(
        "game1",
        "Test Game",
        vec![
            crate::game::state::Player::new(ALICE, "Alice"),
            crate::game::state::Player::new(BOB, "Bob"),
        ],
        42,
    );
    state.status = crate::game::state::GameStatus::InProgress;
    state.turn_number = 1;
    let phelia = battlefield_card(&mut state, ALICE, "Phelia, Exuberant Shepherd");
    let needle = battlefield_card(&mut state, ALICE, "Pithing Needle");
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    declare_attackers(
        &mut state,
        ALICE,
        vec![AttackerInfo {
            object_id: phelia,
            target: AttackTarget::Player(BOB.to_string()),
        }],
    )
    .unwrap();
    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(needle)]),
    )
    .unwrap();
    resolve_all(&mut state);
    assert!(state.exile.contains(&needle));

    advance_to_end_step(&mut state);
    resolve_all(&mut state);

    assert!(state.pending_decision.is_some());
    assert!(
        state
            .pending_triggers
            .iter()
            .all(|trigger| trigger.description != REWARD_DESCRIPTION),
        "the return counter must not become a separate trigger"
    );
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![0])).unwrap();
    resolve_all(&mut state);

    assert_eq!(
        state.objects[&phelia].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
}
