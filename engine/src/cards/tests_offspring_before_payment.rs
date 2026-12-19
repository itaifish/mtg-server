use super::tests_belcher_support::{payments, ISLAND, TRAINER};
use super::tests_support::{add_mana, answer, game, in_hand, permanent, ALICE};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const OFFSPRING_OPTION: u32 = 0;
const OFFSPRING_MANA: usize = 4;
const UNDONE: &str = "Alice's spell was not cast: ";

/// Alice taps for Thundertrap Trainer's {1}{U} and casts it with that
/// payment, as a client that pays automatically does.
fn cast_trainer_paid(state: &mut GameState) -> ObjectId {
    let trainer = in_hand(state, ALICE, TRAINER);
    add_mana(state, ALICE, ManaType::Blue, 2);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: trainer,
            targets: Some(vec![]),
            payment: Some(payments(&[(ManaType::Blue, 1), (ManaType::Blue, 1)])),
            ..Default::default()
        },
    )
    .unwrap();
    trainer
}

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

// CR 601.2b, 601.2h: an optional cost nothing can pay is not offered.
#[test]
fn offspring_is_not_offered_when_no_mana_is_left_for_it() {
    let mut state = game();

    let trainer = cast_trainer_paid(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&trainer));
}

// CR 601.2g: the caster may activate mana abilities for the offspring cost
// chosen after the mana cost was paid.
#[test]
fn offspring_chosen_after_paying_the_mana_cost_taps_lands_for_it() {
    let mut state = game();
    let islands: Vec<ObjectId> = (0..OFFSPRING_MANA)
        .map(|_| permanent(&mut state, ALICE, ISLAND))
        .collect();

    let trainer = cast_trainer_paid(&mut state);
    let decision = state
        .pending_decision
        .as_ref()
        .expect("the offspring offer");
    assert!(matches!(decision.kind, DecisionKind::ChooseMode { .. }));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![OFFSPRING_OPTION]),
    );

    assert!(state.stack.contains(&trainer));
    assert!(islands.iter().all(|island| state.objects[island].tapped));
    let record = state.cast_record(trainer).unwrap();
    assert_eq!(record.optional_costs, vec![OFFSPRING_OPTION]);
}

// CR 732.1: a cast that can't be finished is undone, and the log says why.
#[test]
fn a_cast_undone_after_a_decision_says_why_in_the_log() {
    let mut state = game();
    let islands: Vec<ObjectId> = (0..OFFSPRING_MANA)
        .map(|_| permanent(&mut state, ALICE, ISLAND))
        .collect();
    let trainer = cast_trainer_paid(&mut state);
    for island in &islands {
        state.objects.get_mut(island).unwrap().tapped = true;
    }

    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![OFFSPRING_OPTION]),
    );

    assert!(!state.stack.contains(&trainer));
    assert!(state.pending_decision.is_none());
    assert!(
        log(&state).iter().any(|line| line.starts_with(UNDONE)),
        "{:?}",
        log(&state)
    );
}
