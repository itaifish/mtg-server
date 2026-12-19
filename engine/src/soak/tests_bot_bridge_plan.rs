use super::bot::{Bot, BotAction};
use super::bot_locks::{holds_cards_for_bridge, lock_helps};
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{
    creature, in_hand, land, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

const SEEDS: u64 = 20;
const BRIDGE: &str = "Ensnaring Bridge";
const SMALL: i32 = 2;
const LARGE: i32 = 6;
const FULL_HAND: usize = 6;
/// More power than the maximum hand size (CR 402.2).
const TOO_LARGE: i32 = 10;
const HANDS_BELOW_THE_MAXIMUM: [usize; 2] = [0, 3];

fn card(name: &str) -> CardDefinition {
    card_by_name(name).unwrap().clone()
}

/// CR 402.2
fn maximum_hand_size() -> usize {
    let size = main_phase_game()
        .get_player(ALICE)
        .and_then(|player| player.maximum_hand_size)
        .unwrap();
    size as usize
}

fn fill_hand(state: &mut GameState, player: &str, cards: usize) {
    for _ in 0..cards {
        in_hand(state, player, CardDefinition::default());
    }
}

/// Bob holds Ensnaring Bridge and `other_cards` more cards. Alice controls
/// a creature with `alice_power` and Bob one with `bob_power`, if any.
fn bridge_in_hand(
    alice_power: i32,
    bob_power: Option<i32>,
    other_cards: usize,
) -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    let bridge = in_hand(&mut state, BOB, card(BRIDGE));
    fill_hand(&mut state, BOB, other_cards);
    on_battlefield(&mut state, ALICE, creature(alice_power, alice_power));
    if let Some(power) = bob_power {
        on_battlefield(&mut state, BOB, creature(power, power));
    }
    (state, bridge)
}

/// Alice controls Ensnaring Bridge and creatures with `alice_powers`, and
/// Bob controls creatures with `bob_powers`.
fn bridge_in_play(alice_powers: &[i32], bob_powers: &[i32], alice_hand: usize) -> GameState {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, card(BRIDGE));
    for (player, powers) in [(ALICE, alice_powers), (BOB, bob_powers)] {
        for power in powers {
            on_battlefield(&mut state, player, creature(*power, *power));
        }
    }
    fill_hand(&mut state, ALICE, alice_hand);
    state
}

// CR 508.1c
#[test]
fn a_bridge_helps_a_player_with_a_small_hand_and_no_creatures() {
    let (state, bridge) = bridge_in_hand(SMALL, None, 1);

    assert!(lock_helps(&state, BOB, bridge));
}

#[test]
fn a_bridge_does_not_help_while_the_hand_is_full() {
    let (state, bridge) = bridge_in_hand(SMALL, None, FULL_HAND);

    assert!(!lock_helps(&state, BOB, bridge));
}

#[test]
fn a_bridge_does_not_help_a_player_with_the_bigger_creatures() {
    let (state, bridge) = bridge_in_hand(SMALL, Some(LARGE), 0);

    assert!(!lock_helps(&state, BOB, bridge));
}

#[test]
fn a_spell_with_no_bridge_rule_always_helps() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, BOB, creature(SMALL, SMALL));

    assert!(lock_helps(&state, BOB, spell));
}

#[test]
fn a_player_ahead_on_board_holds_cards_for_the_bridge() {
    let state = bridge_in_play(&[SMALL; 4], &[LARGE], 1);

    assert!(holds_cards_for_bridge(&state, ALICE));
}

#[test]
fn a_player_behind_on_board_empties_the_hand_under_the_bridge() {
    let state = bridge_in_play(&[SMALL], &[LARGE], 1);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

#[test]
fn a_player_ahead_on_board_does_not_hold_cards_that_free_the_smaller_creatures_first() {
    let state = bridge_in_play(&[LARGE, LARGE], &[SMALL], 1);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

#[test]
fn a_player_does_not_hold_cards_that_free_creatures_of_the_same_power_on_both_sides() {
    let state = bridge_in_play(&[LARGE, LARGE], &[LARGE], 1);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

#[test]
fn a_player_with_enough_cards_for_every_creature_does_not_hold() {
    let state = bridge_in_play(&[SMALL], &[SMALL - 1], FULL_HAND);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

// CR 514.1: cleanup keeps the hand at seven cards, and the creature needs
// ten.
#[test]
fn a_player_does_not_hold_cards_for_a_creature_too_large_for_any_hand() {
    let maximum = maximum_hand_size();
    let hands = HANDS_BELOW_THE_MAXIMUM
        .into_iter()
        .chain([maximum, maximum + 1]);

    for hand in hands {
        let state = bridge_in_play(&[TOO_LARGE], &[SMALL], hand);
        assert!(!holds_cards_for_bridge(&state, ALICE), "hand {hand}");
    }
}

#[test]
fn a_player_holds_cards_up_to_the_maximum_hand_size_and_no_further() {
    let maximum = maximum_hand_size();
    let holds = |hand: usize| {
        let state = bridge_in_play(&[maximum as i32], &[SMALL], hand);
        holds_cards_for_bridge(&state, ALICE)
    };

    assert!(holds(maximum));
    assert!(!holds(maximum + 1));
}

#[test]
fn a_player_holds_cards_for_the_creature_beside_one_too_large() {
    let holds = |hand: usize| {
        let state = bridge_in_play(&[TOO_LARGE, SMALL], &[], hand);
        holds_cards_for_bridge(&state, ALICE)
    };

    assert!(holds(SMALL as usize));
    assert!(!holds(SMALL as usize + 1));
}

#[test]
fn a_creature_too_large_for_any_hand_does_not_put_a_player_ahead_on_board() {
    let state = bridge_in_play(&[TOO_LARGE, SMALL], &[LARGE], 1);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

// CR 514.1: cleanup keeps the hand at seven cards, so the Bridge stops the
// opposing creature at every hand size.
#[test]
fn a_player_holds_cards_beside_an_opposing_creature_too_large_for_any_hand() {
    let maximum = maximum_hand_size();
    let holds = |hand: usize| {
        let state = bridge_in_play(&[maximum as i32], &[TOO_LARGE], hand);
        holds_cards_for_bridge(&state, ALICE)
    };

    for hand in HANDS_BELOW_THE_MAXIMUM.into_iter().chain([maximum]) {
        assert!(holds(hand), "hand {hand}");
    }
    assert!(!holds(maximum + 1));
}

#[test]
fn an_opposing_creature_too_large_for_any_hand_does_not_put_the_opponent_ahead_on_board() {
    let state = bridge_in_play(&[SMALL; 4], &[TOO_LARGE, LARGE], 1);

    assert!(holds_cards_for_bridge(&state, ALICE));
}

#[test]
fn a_player_does_not_hold_cards_that_free_the_smaller_creature_beside_one_too_large() {
    let state = bridge_in_play(&[LARGE, LARGE], &[TOO_LARGE, SMALL], 1);

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

// CR 402.2
#[test]
fn a_player_with_no_maximum_hand_size_counts_every_opposing_creature() {
    let mut state = bridge_in_play(&[LARGE], &[TOO_LARGE], 1);
    state.get_player_mut(ALICE).unwrap().maximum_hand_size = None;

    assert!(!holds_cards_for_bridge(&state, ALICE));
}

// CR 402.2
#[test]
fn a_player_with_no_maximum_hand_size_holds_cards_for_any_creature() {
    let mut state = bridge_in_play(&[TOO_LARGE], &[SMALL], maximum_hand_size());
    state.get_player_mut(ALICE).unwrap().maximum_hand_size = None;

    assert!(holds_cards_for_bridge(&state, ALICE));
}

/// The first two actions of a bot for Alice, who controls Ensnaring Bridge
/// and a creature with `power` and holds a land card and a creature card.
/// Bob controls creatures with `bob_powers`.
fn first_two_actions(style: Style, power: i32, bob_powers: &[i32]) -> [Option<BotAction>; 2] {
    let mut state = bridge_in_play(&[power], bob_powers, 0);
    in_hand(&mut state, ALICE, land());
    in_hand(&mut state, ALICE, creature(SMALL, SMALL));
    let mut bot = Bot::new(0, style);
    [(); 2].map(|()| bot.step(&mut state).unwrap())
}

#[test]
fn a_purposeful_bot_plays_its_land_and_keeps_its_spell_in_hand_for_the_bridge() {
    let [land, spell] = first_two_actions(Style::Purposeful, LARGE, &[]);

    assert!(matches!(land, Some(BotAction::PlayLand { .. })));
    assert!(matches!(spell, Some(BotAction::Pass { .. })));
}

#[test]
fn an_extended_bot_does_not_keep_its_spell_in_hand_for_the_bridge() {
    let [land, spell] = first_two_actions(Style::Extended, LARGE, &[]);

    assert!(matches!(land, Some(BotAction::PlayLand { .. })));
    assert!(matches!(spell, Some(BotAction::Cast { .. })));
}

#[test]
fn a_purposeful_bot_keeps_playing_under_a_bridge_that_no_hand_lifts() {
    let [land, spell] = first_two_actions(Style::Purposeful, TOO_LARGE, &[]);

    assert!(matches!(land, Some(BotAction::PlayLand { .. })));
    assert!(matches!(spell, Some(BotAction::Cast { .. })));
}

#[test]
fn a_purposeful_bot_keeps_its_spell_in_hand_beside_an_opposing_creature_no_hand_frees() {
    let [land, spell] = first_two_actions(Style::Purposeful, LARGE, &[TOO_LARGE]);

    assert!(matches!(land, Some(BotAction::PlayLand { .. })));
    assert!(matches!(spell, Some(BotAction::Pass { .. })));
}

#[test]
fn a_purposeful_bot_aims_a_trigger_at_the_bridge_that_stops_it() {
    let mut state = main_phase_game();
    let bridge = on_battlefield(&mut state, BOB, card(BRIDGE));
    let blocker = on_battlefield(&mut state, BOB, creature(SMALL, SMALL));
    on_battlefield(&mut state, ALICE, creature(SMALL, SMALL));
    let decision = PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal: vec![SpellTarget::Object(blocker), SpellTarget::Object(bridge)],
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: String::new(),
        continuation: Continuation {
            answer: AnswerContinuation::TriggerTargets { trigger_index: 0 },
            ..Default::default()
        },
    };
    let aimed = DecisionAnswer::Objects(vec![SpellTarget::Object(bridge)]);

    assert!((0..SEEDS).all(|seed| {
        Bot::new(seed, Style::Purposeful).aimed_answer(&state, &decision) == Some(aimed.clone())
    }));
}
