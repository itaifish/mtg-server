use super::declare_blockers;
use super::tests_support::{
    attack_and_move_to_blocks, block, declare_attackers_step, give_keyword, ALICE, BOB,
};
use crate::engine::actions::tests_support::pass_all;
use crate::game::card::ObjectId;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_creature;
use crate::game::state::GameState;

const PUMP: i32 = 3;

/// Alice's attacker is blocked by a 2/2, and the game is in the first strike
/// damage step after its damage was dealt.
fn first_strike_step(state: &mut GameState, attacker: ObjectId) -> ObjectId {
    let blocker = add_creature(state, BOB, 2, 2);
    attack_and_move_to_blocks(state, &[attacker]);
    declare_blockers(state, BOB, vec![block(blocker, attacker)]).unwrap();
    pass_all(state).unwrap();
    assert_eq!(state.phase, Phase::Combat(CombatStep::FirstStrikeDamage));
    blocker
}

fn pump(state: &mut GameState, object_id: ObjectId) {
    state.add_continuous_effect(ContinuousEffect::new(
        object_id,
        Layer::PowerToughnessC,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(object_id),
        Modification::ModifyPT {
            power: PUMP,
            toughness: 0,
        },
    ));
}

#[test]
fn a_first_striker_that_dealt_no_damage_does_not_deal_damage_in_the_second_step() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 0, 3);
    give_keyword(&mut state, attacker, Keyword::FirstStrike);
    let blocker = first_strike_step(&mut state, attacker);
    pump(&mut state, attacker);

    pass_all(&mut state).unwrap();

    // CR 510.4: it had first strike as the first strike damage step began.
    assert_eq!(state.phase, Phase::Combat(CombatStep::CombatDamage));
    assert_eq!(state.objects[&blocker].damage_marked, 0);
    assert_eq!(state.objects[&attacker].damage_marked, 2);
}

#[test]
fn a_creature_that_gains_first_strike_after_the_first_step_still_deals_damage() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 3, 3);
    let first_striker = add_creature(&mut state, ALICE, 1, 1);
    give_keyword(&mut state, first_striker, Keyword::FirstStrike);
    let blocker = add_creature(&mut state, BOB, 4, 4);
    attack_and_move_to_blocks(&mut state, &[attacker, first_striker]);
    declare_blockers(&mut state, BOB, vec![block(blocker, attacker)]).unwrap();
    pass_all(&mut state).unwrap();
    give_keyword(&mut state, attacker, Keyword::FirstStrike);

    pass_all(&mut state).unwrap();

    // CR 510.4: it had neither first strike nor double strike.
    assert_eq!(state.objects[&blocker].damage_marked, 3);
}

#[test]
fn a_first_striker_that_gains_double_strike_deals_damage_again() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 1, 3);
    give_keyword(&mut state, attacker, Keyword::FirstStrike);
    let blocker = first_strike_step(&mut state, attacker);
    assert_eq!(state.objects[&blocker].damage_marked, 1);
    give_keyword(&mut state, attacker, Keyword::DoubleStrike);

    pass_all(&mut state).unwrap();

    assert!(!state.battlefield.contains(&blocker));
}
