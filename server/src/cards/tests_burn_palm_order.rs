use super::tests_burn_support::{
    cast_with_red, palm_names, settle, BOLT, SPELL_DAMAGE, STARTING_LIFE,
};
use super::tests_ponza_support::{alice_has_priority, bob_has_priority};
use super::tests_support::{answer, game, in_hand, life, permanent, player, resolve, ALICE, BOB};
use crate::game::continuous::class_level_counter;
use crate::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const LEVEL_COUNTERS: u32 = 2;
const TALENT_BONUS: i32 = 2;
const ONE_RED: u32 = 1;
const BONUS_FIRST: u32 = 0;
const SHIELD_FIRST: u32 = 1;
const SETTLE_LIMIT: usize = 8;

fn talent_at_level_three(state: &mut GameState, owner: &str) {
    let talent = permanent(state, owner, "Artist's Talent");
    state
        .objects
        .get_mut(&talent)
        .unwrap()
        .add_counters(class_level_counter(), LEVEL_COUNTERS);
}

fn order_options(state: &GameState) -> Vec<String> {
    match &state
        .pending_decision
        .as_ref()
        .expect("an order choice")
        .kind
    {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!(
            "expected an order choice, got {other:?}; prompt={:?}",
            state.pending_decision.as_ref().map(|d| &d.prompt)
        ),
    }
}

fn choose_order(state: &mut GameState, index: u32) {
    assert_eq!(order_options(state).len(), 2);
    answer(state, ALICE, DecisionAnswer::Modes(vec![index]));
}

/// Answers the discard of Artist's Talent, then stops at the order choice
/// the damage asks for.
fn settle_past_talent(state: &mut GameState) {
    for _ in 0..SETTLE_LIMIT {
        let Some(decision) = state.pending_decision.as_ref() else {
            if state.stack.is_empty() {
                return;
            }
            resolve(state);
            continue;
        };
        match decision.kind {
            DecisionKind::YesNo => answer(state, BOB, DecisionAnswer::YesNo(false)),
            DecisionKind::ChooseMode { .. } => return,
            ref other => panic!("unexpected decision while settling: {other:?}"),
        }
    }
    panic!("the damage did not ask for an order")
}

fn bob_casts_bolt(state: &mut GameState) -> crate::game::card::ObjectId {
    let bolt = in_hand(state, BOB, BOLT);
    bob_has_priority(state);
    cast_with_red(state, BOB, bolt, ONE_RED, vec![player(ALICE)]).unwrap();
    bolt
}

// CR 616.1e: the player the damage would be dealt to chooses which of the
// damage bonus and the prevention shield applies first.
#[test]
fn the_player_may_apply_the_prevention_shield_before_the_damage_bonus() {
    let mut state = game();
    talent_at_level_three(&mut state, BOB);
    let bolt = bob_casts_bolt(&mut state);
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bolt);

    settle_past_talent(&mut state);
    let decision = state.pending_decision.as_ref().expect("an order choice");
    assert_eq!(decision.player_id, ALICE);
    let options = order_options(&state);
    assert!(
        options[BONUS_FIRST as usize].contains("more damage"),
        "{options:?}"
    );
    assert!(
        options[SHIELD_FIRST as usize].contains("prevent"),
        "{options:?}"
    );
    choose_order(&mut state, SHIELD_FIRST);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
    assert!(state.turn_trackers.deflections.is_empty());
}

// CR 616.1e, 614.1a, 615.5: with the bonus first, the shield prevents the
// increased damage and the Palm deals that much to the source's
// controller.
#[test]
fn the_player_may_apply_the_damage_bonus_before_the_prevention_shield() {
    let mut state = game();
    talent_at_level_three(&mut state, BOB);
    let bolt = bob_casts_bolt(&mut state);
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bolt);

    settle_past_talent(&mut state);
    choose_order(&mut state, BONUS_FIRST);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - SPELL_DAMAGE - TALENT_BONUS
    );
    assert!(state.turn_trackers.deflections.is_empty());
}

// CR 616.1: only one effect applies, so the damage needs no choice.
#[test]
fn the_prevention_shield_applies_without_an_order_choice_when_no_bonus_applies() {
    let mut state = game();
    let bolt = bob_casts_bolt(&mut state);
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bolt);

    settle(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(life(&state, BOB), STARTING_LIFE - SPELL_DAMAGE);
}

// CR 609.7a: the source chosen for the shield is the spell as it was cast,
// also after a decision waits for the order.
#[test]
fn the_order_choice_keeps_the_chosen_spell_as_its_source() {
    let mut state = game();
    talent_at_level_three(&mut state, BOB);
    let bolt = bob_casts_bolt(&mut state);
    alice_has_priority(&mut state);
    palm_names(&mut state, ALICE, bolt);

    settle_past_talent(&mut state);

    let decision = state.pending_decision.as_ref().expect("an order choice");
    let AnswerContinuation::DamageReplacement { damage, .. } = &decision.continuation.answer else {
        panic!("expected a damage replacement answer")
    };
    let chosen = state.turn_trackers.deflections[0].chosen.unwrap();
    assert_eq!(damage.dealt_as, Some(chosen));
    assert_eq!(chosen.zone, ZoneType::Stack);
    assert_eq!(
        state.stack.entry(bolt).unwrap().source_stay,
        Some(chosen),
        "the spell entry keeps the identity of the cast"
    );
}
