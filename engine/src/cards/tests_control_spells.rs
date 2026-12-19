use super::tests_affinity_support::{is_on_battlefield, paid};
use super::tests_control_support::{is_tapped, library};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, pass_priority, play_land,
};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, Phase};
use crate::game::state::{BlockerInfo, DecisionAnswer, DecisionKind, GameState};

const STARTING_LIFE: i32 = 20;
const UNDOING_HAND: usize = 7;
const LIBRARY_SIZE: usize = 12;
const FIELD_LIFE: i32 = 3;
const BOB_INDEX: usize = 1;
const ALICE_INDEX: usize = 0;

fn fill_library(state: &mut GameState, owner: &str) {
    let names = vec!["Plains"; LIBRARY_SIZE];
    in_library(state, owner, &names);
}

/// Bob is the active player, and Alice has priority in his main phase.
fn bobs_turn_alice_has_priority(state: &mut GameState) {
    state.active_player_index = BOB_INDEX;
    state.priority_index = ALICE_INDEX;
}

#[test]
fn preordain_scries_two_then_draws_a_card() {
    let mut state = game();
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let cards = in_library(&mut state, ALICE, &["Plains", "Island", "Solitude"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    resolve(&mut state);
    // Solitude, the top card, goes to the bottom. Island stays on top.
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![cards[1]]);
    assert_eq!(library(&state, ALICE), vec![cards[2], cards[0]]);
    assert_eq!(graveyard(&state, ALICE), vec![preordain]);
}

// CR 723.1: the spell is exiled from the stack, and the game skips to the
// cleanup step, so the next turn begins.
#[test]
fn days_undoing_refills_both_hands_and_ends_the_turn() {
    let mut state = game();
    let undoing = in_hand(&mut state, ALICE, "Day's Undoing");
    in_hand(&mut state, ALICE, "Silence");
    in_graveyard(&mut state, ALICE, "Erode");
    in_hand(&mut state, BOB, "Lightning Bolt");
    in_graveyard(&mut state, BOB, "Guide of Souls");
    fill_library(&mut state, ALICE);
    fill_library(&mut state, BOB);
    let turn = state.turn_number;
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    cast(&mut state, ALICE, undoing, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), UNDOING_HAND);
    assert!(graveyard(&state, ALICE).is_empty());
    assert!(graveyard(&state, BOB).is_empty());
    assert!(state.exile.contains(&undoing));
    assert!(state.stack.is_empty());
    assert_eq!(state.turn_number, turn + 1);
    assert_eq!(state.active_player().id, BOB);
    // Bob drew seven, then one more in the draw step of his turn if the
    // game has reached it.
    assert!(hand(&state, BOB).len() >= UNDOING_HAND);
    assert_eq!(
        library(&state, ALICE).len(),
        LIBRARY_SIZE + 2 - UNDOING_HAND
    );
}

#[test]
fn days_undoing_gives_an_opponent_one_card_under_narset() {
    let mut state = game();
    let undoing = in_hand(&mut state, ALICE, "Day's Undoing");
    permanent(&mut state, ALICE, "Narset, Parter of Veils");
    in_hand(&mut state, BOB, "Lightning Bolt");
    in_hand(&mut state, BOB, "Guide of Souls");
    fill_library(&mut state, ALICE);
    fill_library(&mut state, BOB);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    cast(&mut state, ALICE, undoing, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), UNDOING_HAND);
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert_eq!(hand(&state, BOB).len(), 1);
    assert!(!state.get_player(BOB).unwrap().has_lost);
}

// CR 608.2n: on another player's turn the turn goes on, and the spell goes
// to the graveyard after the shuffle.
#[test]
fn days_undoing_on_an_opponents_turn_does_not_end_the_turn() {
    let mut state = game();
    let undoing = in_hand(&mut state, ALICE, "Day's Undoing");
    let teferi = permanent(&mut state, ALICE, "Teferi, Time Raveler");
    fill_library(&mut state, ALICE);
    fill_library(&mut state, BOB);
    activate_ability(&mut state, ALICE, teferi, 0, vec![], &[]).unwrap();
    resolve(&mut state);
    bobs_turn_alice_has_priority(&mut state);
    let turn = state.turn_number;
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    cast(&mut state, ALICE, undoing, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(state.turn_number, turn);
    assert_eq!(state.phase, Phase::PrecombatMain);
    assert_eq!(graveyard(&state, ALICE), vec![undoing]);
    assert_eq!(hand(&state, BOB).len(), UNDOING_HAND);
}

#[test]
fn erode_destroys_a_creature_and_its_controller_fetches_a_tapped_basic_land() {
    let mut state = game();
    let erode = in_hand(&mut state, ALICE, "Erode");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let cards = in_library(
        &mut state,
        BOB,
        &["Sacred Foundry", "Mountain", "Lightning Bolt"],
    );
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, erode, vec![object(guide)]).unwrap();
    resolve(&mut state);
    assert!(graveyard(&state, BOB).contains(&guide));
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, BOB);
    assert_eq!(decision.kind, DecisionKind::YesNo);
    answer(&mut state, BOB, DecisionAnswer::YesNo(true));
    settle(&mut state);

    let mountain = cards[1];
    assert!(is_on_battlefield(&state, mountain));
    assert!(is_tapped(&state, mountain));
    assert_eq!(state.objects[&mountain].controller(), BOB);
    assert!(
        !is_on_battlefield(&state, cards[0]),
        "a shock land is not basic"
    );
    assert_eq!(graveyard(&state, ALICE), vec![erode]);
}

#[test]
fn erode_destroys_a_planeswalker_and_its_controller_may_decline_the_search() {
    let mut state = game();
    let erode = in_hand(&mut state, ALICE, "Erode");
    let karn = permanent(&mut state, BOB, "Karn, the Great Creator");
    let mountain = in_library(&mut state, BOB, &["Mountain"])[0];
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, erode, vec![object(karn)]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(false));

    assert!(graveyard(&state, BOB).contains(&karn));
    assert_eq!(library(&state, BOB), vec![mountain]);
    assert!(state.pending_decision.is_none());
}

#[test]
fn razorgrass_ambush_deals_three_damage_to_an_attacking_creature() {
    let mut state = game();
    let ambush = in_hand(&mut state, BOB, "Razorgrass Ambush");
    let attacker = permanent(&mut state, ALICE, "Grizzly Bears");
    let idle = permanent(&mut state, ALICE, "Guide of Souls");
    attack_bob(&mut state, &[attacker]);
    pass_priority(&mut state, ALICE).unwrap();
    add_mana(&mut state, BOB, ManaType::White, 2);

    assert!(cast(&mut state, BOB, ambush, vec![object(idle)]).is_err());
    cast(&mut state, BOB, ambush, vec![object(attacker)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&attacker));
    assert!(is_on_battlefield(&state, idle));
}

#[test]
fn razorgrass_ambush_can_target_a_blocking_creature() {
    let mut state = game();
    let ambush = in_hand(&mut state, ALICE, "Razorgrass Ambush");
    let attacker = permanent(&mut state, ALICE, "Grizzly Bears");
    let blocker = permanent(&mut state, BOB, "Guide of Souls");
    attack_bob(&mut state, &[attacker]);
    resolve(&mut state);
    assert_eq!(state.phase, Phase::Combat(CombatStep::DeclareBlockers));
    let blocks = vec![BlockerInfo {
        object_id: blocker,
        blocking: attacker,
        removed: false,
    }];
    declare_blockers(&mut state, BOB, blocks).unwrap();
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, ambush, vec![object(blocker)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&blocker));
}

// CR 712.12: the card is played as its back face, Razorgrass Field.
#[test]
fn razorgrass_ambush_is_played_as_a_land_that_taps_for_white() {
    let mut state = game();
    let ambush = in_hand(&mut state, ALICE, "Razorgrass Ambush");

    play_land(&mut state, ALICE, ambush).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(is_on_battlefield(&state, ambush));
    assert!(!is_tapped(&state, ambush));
    assert_eq!(state.objects[&ambush].definition.name, "Razorgrass Field");
    assert_eq!(life(&state, ALICE), STARTING_LIFE - FIELD_LIFE);
    activate_mana_ability(&mut state, ALICE, ambush, 0).unwrap();
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::White),
        1
    );
}

#[test]
fn silence_stops_each_opponent_from_casting_spells_this_turn() {
    let mut state = game();
    let silence = in_hand(&mut state, ALICE, "Silence");
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Red, 1);

    cast(&mut state, ALICE, silence, vec![]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    assert!(cast(&mut state, BOB, bolt, vec![player(ALICE)]).is_err());
    assert_eq!(hand(&state, BOB), vec![bolt]);
}

#[test]
fn mystical_dispute_costs_two_less_against_a_blue_spell_and_counters_it() {
    let mut state = game();
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, dispute, vec![object(preordain)]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![preordain]);
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(graveyard(&state, BOB), vec![dispute]);
}

#[test]
fn mystical_dispute_costs_three_against_a_spell_that_is_not_blue() {
    let mut state = game();
    let silence = in_hand(&mut state, ALICE, "Silence");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, silence, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    assert!(cast(&mut state, BOB, dispute, vec![object(silence)]).is_err());
    add_mana(&mut state, BOB, ManaType::Blue, 2);
    cast(&mut state, BOB, dispute, vec![object(silence)]).unwrap();
}

#[test]
fn mystical_dispute_does_not_counter_a_spell_whose_controller_pays_three() {
    let mut state = game();
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    for _ in 0..3 {
        permanent(&mut state, ALICE, "Island");
    }
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, dispute, vec![object(preordain)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
}

#[test]
fn supreme_verdict_destroys_all_creatures() {
    let mut state = game();
    let verdict = in_hand(&mut state, ALICE, "Supreme Verdict");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let karn = permanent(&mut state, BOB, "Karn, the Great Creator");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast(&mut state, ALICE, verdict, vec![]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bears));
    assert!(graveyard(&state, BOB).contains(&guide));
    assert!(is_on_battlefield(&state, karn));
}

// CR 101.2: Mystical Dispute resolves and does nothing to the spell.
#[test]
fn supreme_verdict_cannot_be_countered() {
    let mut state = game();
    let verdict = in_hand(&mut state, ALICE, "Supreme Verdict");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    cast(&mut state, ALICE, verdict, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, dispute, vec![object(verdict)]).unwrap();
    resolve(&mut state);
    assert!(state.stack.contains(&verdict));
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&guide));
    assert_eq!(graveyard(&state, ALICE), vec![verdict]);
}

// A client builds its payment from the listed cost of {2}{U}. Against a
// blue spell the reduced cost is paid from the pool, and the rest stays.
#[test]
fn mystical_dispute_takes_the_reduced_cost_from_the_pool_when_the_payment_was_for_three() {
    let mut state = game();
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 3);
    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    let request = CastRequest {
        object_id: dispute,
        targets: Some(vec![object(preordain)]),
        payment: Some(vec![paid(ManaType::Blue, 2), paid(ManaType::Blue, 1)]),
        ..Default::default()
    };

    cast_spell_with(&mut state, BOB, request).unwrap();

    let pool = &state.get_player(BOB).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Blue), 2);
}
