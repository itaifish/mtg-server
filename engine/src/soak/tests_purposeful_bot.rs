use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use super::bot::{Bot, BotAction};
use super::combat::attack;
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield};
use crate::engine::actions::{cast_spell_with, pass_priority};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_creature;
use crate::game::state::{
    AnswerContinuation, AttackTarget, Continuation, DecisionAnswer, DecisionKind, GameState,
    PendingDecision,
};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const SEEDS: u64 = 40;
const ATTACKERS: usize = 3;
/// Bounds on how many of `SEEDS` bots take a choice the bot makes 75% or
/// 90% of the time.
const MOST_SEEDS: usize = 24;
const SWEEPER_MANA: u32 = 4;

fn card(name: &str) -> CardDefinition {
    card_by_name(name).unwrap().clone()
}

/// Alice's declare attackers step with three creatures that can attack.
fn attack_step() -> GameState {
    let mut state = main_phase_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    for _ in 0..ATTACKERS {
        let creature = add_creature(&mut state, ALICE, 2, 2);
        state.objects.get_mut(&creature).unwrap().summoning_sick = false;
    }
    state
}

fn attackers_declared(state: &GameState, seed: u64, press: bool) -> usize {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let targets = [AttackTarget::Player(BOB.into())];
    let (count, _) = attack(&mut rng, &mut state.clone(), ALICE, &targets, press).unwrap();
    count
}

/// A triggered ability with "up to one target" and these legal targets.
fn choose_one_of(legal: Vec<SpellTarget>) -> PendingDecision {
    let continuation = Continuation {
        answer: AnswerContinuation::TriggerTargets { trigger_index: 0 },
        ..Default::default()
    };
    PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::ChooseObjects {
            min: 0,
            max: 1,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: String::new(),
        continuation,
    }
}

#[test]
fn the_purposeful_bot_attacks_with_everything_when_nothing_can_block() {
    let state = attack_step();

    assert!((0..SEEDS).all(|seed| attackers_declared(&state, seed, true) == ATTACKERS));
    assert!((0..SEEDS).any(|seed| attackers_declared(&state, seed, false) < ATTACKERS));
}

#[test]
fn the_purposeful_bot_holds_creatures_back_from_an_untapped_blocker() {
    let mut state = attack_step();
    add_creature(&mut state, BOB, 2, 2);

    assert!((0..SEEDS).any(|seed| attackers_declared(&state, seed, true) < ATTACKERS));
}

#[test]
fn a_tapped_creature_does_not_hold_the_attack_back() {
    let mut state = attack_step();
    let tapped = add_creature(&mut state, BOB, 2, 2);
    state.objects.get_mut(&tapped).unwrap().tapped = true;

    assert!((0..SEEDS).all(|seed| attackers_declared(&state, seed, true) == ATTACKERS));
}

#[test]
fn the_purposeful_bot_aims_a_decision_at_the_opponent() {
    let mut state = main_phase_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);
    let theirs = add_creature(&mut state, BOB, 2, 2);
    let decision = choose_one_of(vec![SpellTarget::Object(mine), SpellTarget::Object(theirs)]);

    let answers: Vec<DecisionAnswer> = (0..SEEDS)
        .filter_map(|seed| Bot::new(seed, Style::Purposeful).aimed_answer(&state, &decision))
        .collect();

    assert!(answers.len() > MOST_SEEDS);
    let aimed = DecisionAnswer::Objects(vec![SpellTarget::Object(theirs)]);
    assert!(answers.iter().all(|answer| *answer == aimed));
}

#[test]
fn the_purposeful_bot_chooses_no_target_over_a_permanent_it_controls() {
    let mut state = main_phase_game();
    let mine = add_creature(&mut state, ALICE, 2, 2);
    let decision = choose_one_of(vec![SpellTarget::Object(mine)]);

    let answers: Vec<DecisionAnswer> = (0..SEEDS)
        .filter_map(|seed| Bot::new(seed, Style::Purposeful).aimed_answer(&state, &decision))
        .collect();

    assert!(answers.len() > MOST_SEEDS);
    let no_target = DecisionAnswer::Objects(vec![]);
    assert!(answers.iter().all(|answer| *answer == no_target));
}

#[test]
fn a_choice_that_is_not_the_targets_of_a_trigger_is_left_to_chance() {
    let mut state = main_phase_game();
    let theirs = add_creature(&mut state, BOB, 2, 2);
    let decision = PendingDecision {
        continuation: Continuation::default(),
        ..choose_one_of(vec![SpellTarget::Object(theirs)])
    };

    let answer = Bot::new(0, Style::Purposeful).aimed_answer(&state, &decision);

    assert_eq!(answer, None);
}

/// Solitude with a white card to exile: the cast asks which cost to pay.
fn solitude_asks_for_its_cost() -> (GameState, PendingDecision) {
    let mut state = main_phase_game();
    let solitude = in_hand(&mut state, ALICE, card("Solitude"));
    in_hand(&mut state, ALICE, card("Silence"));
    let request = CastRequest {
        object_id: solitude,
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    let decision = state.pending_decision.clone().unwrap();
    (state, decision)
}

#[test]
fn the_purposeful_bot_pays_the_mana_cost_most_of_the_time() {
    let (state, decision) = solitude_asks_for_its_cost();
    let mana_cost = DecisionAnswer::Modes(vec![0]);

    let answers: Vec<DecisionAnswer> = (0..SEEDS)
        .filter_map(|seed| Bot::new(seed, Style::Purposeful).cast_answer(&state, &decision))
        .collect();

    assert!(answers.len() > MOST_SEEDS && answers.len() < SEEDS as usize);
    assert!(answers.iter().all(|answer| *answer == mana_cost));
    assert_eq!(
        Bot::new(0, Style::Extended).cast_answer(&state, &decision),
        None
    );
}

/// Bob holds Mystical Dispute with one Island, and Alice's blue spell is
/// the only spell on the stack.
fn dispute_against_a_blue_spell() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    in_hand(&mut state, BOB, card("Mystical Dispute"));
    let island = on_battlefield(&mut state, BOB, card("Island"));
    let preordain = in_hand(&mut state, ALICE, card("Preordain"));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, 1);
    let request = CastRequest {
        object_id: preordain,
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    (state, island)
}

// CR 601.2f: the bot taps for the cost the action lists, which is {U}
// against a blue spell.
#[test]
fn the_bot_taps_one_land_for_a_spell_that_its_target_makes_cheaper() {
    let (state, island) = dispute_against_a_blue_spell();

    let casts: Vec<usize> = (0..SEEDS)
        .filter_map(|seed| {
            let mut trial = state.clone();
            let action = Bot::new(seed, Style::Purposeful).step(&mut trial).unwrap();
            match action {
                Some(BotAction::Cast { taps, .. }) => {
                    assert!(trial.objects[&island].tapped);
                    Some(taps)
                }
                _ => None,
            }
        })
        .collect();

    assert!(!casts.is_empty());
    assert!(casts.iter().all(|taps| *taps == 1));
}

/// Alice's main phase with the sorcery in hand, the mana for it, and
/// creatures on each side.
fn sweeper_in_hand(name: &str, mine: usize, theirs: usize) -> GameState {
    let mut state = main_phase_game();
    in_hand(&mut state, ALICE, card(name));
    for mana in [ManaType::White, ManaType::Blue] {
        state
            .get_player_mut(ALICE)
            .unwrap()
            .mana_pool
            .add(mana, SWEEPER_MANA);
    }
    for _ in 0..mine {
        add_creature(&mut state, ALICE, 2, 2);
    }
    for _ in 0..theirs {
        add_creature(&mut state, BOB, 2, 2);
    }
    state
}

fn casts_of(state: &GameState, style: Style) -> usize {
    (0..SEEDS)
        .filter(|seed| {
            let action = Bot::new(*seed, style).step(&mut state.clone()).unwrap();
            matches!(action, Some(BotAction::Cast { .. }))
        })
        .count()
}

#[test]
fn the_purposeful_bot_seldom_destroys_all_creatures_when_it_has_the_most() {
    for sweeper in ["Supreme Verdict", "Wrath of the Skies"] {
        let ahead = sweeper_in_hand(sweeper, 2, 1);
        let behind = sweeper_in_hand(sweeper, 1, 2);

        assert_eq!(casts_of(&ahead, Style::Extended), SEEDS as usize);
        assert!(casts_of(&ahead, Style::Purposeful) < SEEDS as usize - MOST_SEEDS);
        assert_eq!(casts_of(&behind, Style::Purposeful), SEEDS as usize);
    }
}

#[test]
fn the_purposeful_bot_casts_a_spell_that_hits_no_creature_of_its_side() {
    let state = sweeper_in_hand("Preordain", 2, 0);

    assert_eq!(casts_of(&state, Style::Purposeful), SEEDS as usize);
}

/// Alice's main phase with Prismatic Ending, the mana for it, and Mind
/// Stone on `controller`'s side as its only legal target.
fn removal_with_one_target(controller: &str) -> GameState {
    let mut state = main_phase_game();
    in_hand(&mut state, ALICE, card("Prismatic Ending"));
    on_battlefield(&mut state, controller, card("Mind Stone"));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::White, SWEEPER_MANA);
    state
}

#[test]
fn the_purposeful_bot_seldom_aims_removal_at_a_permanent_it_controls() {
    let mine = removal_with_one_target(ALICE);
    let theirs = removal_with_one_target(BOB);

    assert_eq!(casts_of(&mine, Style::Extended), SEEDS as usize);
    assert!(casts_of(&mine, Style::Purposeful) < SEEDS as usize - MOST_SEEDS);
    assert_eq!(casts_of(&theirs, Style::Purposeful), SEEDS as usize);
}
