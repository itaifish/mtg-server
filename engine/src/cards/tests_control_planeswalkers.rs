use super::tests_affinity_support::{is_on_battlefield, paid};
use super::tests_control_support::{choose_objects, legal_objects, library};
use super::tests_rakdos_support::answer_first;
use super::tests_support::{
    add_mana, cast, game, graveyard, hand, in_hand, in_library, object, permanent, player, resolve,
    ALICE, BOB,
};
use crate::engine::actions::{activate_ability, pass_priority};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::GameState;

const NARSET_LOYALTY: u32 = 5;
const NARSET_LOOK: usize = 0;
const TEFERI_LOYALTY: u32 = 4;
const TEFERI_PLUS: usize = 0;
const TEFERI_MINUS: usize = 1;
const SANITARIUM_LOOT: usize = 1;
const BOB_INDEX: usize = 1;
const ALICE_INDEX: usize = 0;

/// Bob is the active player, and Alice has priority in his main phase.
fn bobs_turn_alice_has_priority(state: &mut GameState) {
    state.active_player_index = BOB_INDEX;
    state.priority_index = ALICE_INDEX;
}

/// Bob is the active player and has priority in his main phase.
fn bobs_main_phase(state: &mut GameState) {
    state.active_player_index = BOB_INDEX;
    state.priority_index = BOB_INDEX;
}

fn loyalty(state: &GameState, planeswalker: ObjectId) -> u32 {
    state.objects[&planeswalker].total_loyalty()
}

fn loot(state: &mut GameState, sanitarium: ObjectId) {
    state.objects.get_mut(&sanitarium).unwrap().tapped = false;
    add_mana(state, ALICE, ManaType::Colorless, 2);
    let payment = [paid(ManaType::Colorless, 2)];
    activate_ability(state, ALICE, sanitarium, SANITARIUM_LOOT, vec![], &payment).unwrap();
    resolve(state);
    while let Some(decision) = &state.pending_decision {
        let player_id = decision.player_id.clone();
        let first = legal_objects(state)[0];
        choose_objects(state, &player_id, &[first]);
    }
}

// CR 101.2, 121.2b: the second draw of the turn does not happen, and the
// player does not lose for it.
#[test]
fn narset_stops_the_second_card_an_opponent_would_draw_each_turn() {
    let mut state = game();
    let narset = permanent(&mut state, ALICE, "Narset, Parter of Veils");
    let sanitarium = permanent(&mut state, ALICE, "Geier Reach Sanitarium");
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    in_library(&mut state, BOB, &["Mountain", "Mountain", "Mountain"]);
    in_hand(&mut state, BOB, "Lightning Bolt");
    in_hand(&mut state, BOB, "Lightning Bolt");

    loot(&mut state, sanitarium);
    assert_eq!(library(&state, BOB).len(), 2);
    assert_eq!(hand(&state, BOB).len(), 2);
    loot(&mut state, sanitarium);

    assert_eq!(library(&state, BOB).len(), 2, "Bob drew no second card");
    assert_eq!(hand(&state, BOB).len(), 1, "Bob still discarded");
    assert_eq!(library(&state, ALICE).len(), 1, "Alice drew both times");
    assert_eq!(loyalty(&state, narset), NARSET_LOYALTY);
    assert!(!state.get_player(BOB).unwrap().has_lost);
}

#[test]
fn narset_limit_is_counted_again_in_the_next_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, "Narset, Parter of Veils");
    let sanitarium = permanent(&mut state, ALICE, "Geier Reach Sanitarium");
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    in_library(&mut state, BOB, &["Mountain", "Mountain", "Mountain"]);
    loot(&mut state, sanitarium);
    state.phase = Phase::Ending(EndingStep::End);

    resolve(&mut state);
    assert_eq!(state.active_player().id, BOB);
    while state.phase != Phase::PrecombatMain {
        resolve(&mut state);
    }

    assert_eq!(library(&state, BOB).len(), 1, "Bob drew for his turn");
}

#[test]
fn narset_minus_two_takes_a_noncreature_nonland_card_from_the_top_four() {
    let mut state = game();
    let narset = permanent(&mut state, ALICE, "Narset, Parter of Veils");
    let fifth = in_library(&mut state, ALICE, &["Island"])[0];
    let top = in_library(
        &mut state,
        ALICE,
        &["Solitude", "Plains", "Silence", "Isochron Scepter"],
    );

    activate_ability(&mut state, ALICE, narset, NARSET_LOOK, vec![], &[]).unwrap();
    resolve(&mut state);
    let mut legal = legal_objects(&state);
    legal.sort_unstable();
    assert_eq!(legal, vec![top[2], top[3]]);
    choose_objects(&mut state, ALICE, &[top[2]]);

    assert_eq!(hand(&state, ALICE), vec![top[2]]);
    assert_eq!(loyalty(&state, narset), NARSET_LOYALTY - 2);
    let library = library(&state, ALICE);
    assert_eq!(library.last(), Some(&fifth));
    assert_eq!(library.len(), 4);
}

#[test]
fn narset_minus_two_may_take_nothing() {
    let mut state = game();
    let narset = permanent(&mut state, ALICE, "Narset, Parter of Veils");
    let top = in_library(&mut state, ALICE, &["Plains", "Silence"]);

    activate_ability(&mut state, ALICE, narset, NARSET_LOOK, vec![], &[]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);

    assert!(hand(&state, ALICE).is_empty());
    let mut library = library(&state, ALICE);
    library.sort_unstable();
    assert_eq!(library, top);
}

// CR 701.20e: Alice looks at both cards although she can take neither.
#[test]
fn narset_minus_two_with_no_card_to_take_shows_the_cards_and_puts_them_on_the_bottom() {
    let mut state = game();
    let narset = permanent(&mut state, ALICE, "Narset, Parter of Veils");
    in_library(&mut state, ALICE, &["Plains", "Solitude"]);

    activate_ability(&mut state, ALICE, narset, NARSET_LOOK, vec![], &[]).unwrap();
    resolve(&mut state);

    let prompt = &state.pending_decision.as_ref().unwrap().prompt;
    assert!(prompt.contains("Plains") && prompt.contains("Solitude"));
    assert!(legal_objects(&state).is_empty());
    choose_objects(&mut state, ALICE, &[]);

    assert!(state.pending_decision.is_none());
    assert!(hand(&state, ALICE).is_empty());
    assert_eq!(library(&state, ALICE).len(), 2);
}

// CR 307.5: on Alice's turn Bob can't cast an instant, and on his turn he
// can't cast one while a spell is on the stack.
#[test]
fn teferi_lets_each_opponent_cast_spells_only_at_sorcery_speed() {
    let mut state = game();
    permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let guide = in_hand(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::White, 1);
    pass_priority(&mut state, ALICE).unwrap();

    assert!(cast(&mut state, BOB, bolt, vec![player(ALICE)]).is_err());

    bobs_main_phase(&mut state);
    cast(&mut state, BOB, guide, vec![]).unwrap();
    assert!(cast(&mut state, BOB, bolt, vec![player(ALICE)]).is_err());
    resolve(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
}

#[test]
fn teferi_does_not_slow_his_controller() {
    let mut state = game();
    permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let silence = in_hand(&mut state, ALICE, "Silence");
    bobs_turn_alice_has_priority(&mut state);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, silence, vec![]).unwrap();
}

#[test]
fn teferi_plus_one_lets_sorceries_be_cast_as_though_they_had_flash_until_your_next_turn() {
    let mut state = game();
    let teferi = permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let verdict = in_hand(&mut state, ALICE, "Supreme Verdict");
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    in_library(&mut state, BOB, &["Mountain", "Mountain"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    bobs_turn_alice_has_priority(&mut state);
    assert!(cast(&mut state, ALICE, preordain, vec![]).is_err());
    state.active_player_index = ALICE_INDEX;

    activate_ability(&mut state, ALICE, teferi, TEFERI_PLUS, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(loyalty(&state, teferi), TEFERI_LOYALTY + 1);
    bobs_turn_alice_has_priority(&mut state);
    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    resolve(&mut state);
    while state.pending_decision.is_some() {
        answer_first(&mut state);
    }

    // The permission ends as Alice's next turn begins.
    state.phase = Phase::Ending(EndingStep::End);
    resolve(&mut state);
    assert_eq!(state.active_player().id, ALICE);
    bobs_turn_alice_has_priority(&mut state);
    add_mana(&mut state, ALICE, ManaType::White, 3);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    assert!(cast(&mut state, ALICE, verdict, vec![]).is_err());
}

#[test]
fn teferi_minus_three_returns_a_creature_and_draws_a_card() {
    let mut state = game();
    let teferi = permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let karn = permanent(&mut state, BOB, "Karn, the Great Creator");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];

    let at_planeswalker = activate_ability(
        &mut state,
        ALICE,
        teferi,
        TEFERI_MINUS,
        vec![object(karn)],
        &[],
    );
    assert!(at_planeswalker.is_err());
    activate_ability(
        &mut state,
        ALICE,
        teferi,
        TEFERI_MINUS,
        vec![object(guide)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, BOB), vec![guide]);
    assert_eq!(hand(&state, ALICE), vec![top]);
    assert_eq!(loyalty(&state, teferi), TEFERI_LOYALTY - 3);
    assert!(is_on_battlefield(&state, teferi));
}

// CR 115.1b: "up to one target" may be no target.
#[test]
fn teferi_minus_three_with_no_target_draws_a_card() {
    let mut state = game();
    let teferi = permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let top = in_library(&mut state, ALICE, &["Plains"])[0];

    activate_ability(&mut state, ALICE, teferi, TEFERI_MINUS, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
    assert!(graveyard(&state, ALICE).is_empty());
}
