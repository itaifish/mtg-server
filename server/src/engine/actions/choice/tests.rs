use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{
    assert_illegal, cast_and_resolve, graveyard, in_hand, life, main_phase_game, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

const COUNT: u32 = 1;
const STARTING_LIFE: i32 = 20;
const LIFE_GAIN: u32 = 1;
const OTHER_LIFE_GAIN: u32 = 5;
const NUMBER_MIN: u32 = 2;
const NUMBER_MAX: u32 = 4;
const OUTSIDE_NUMBER: u32 = 5;

fn pending(kind: DecisionKind, answer: AnswerContinuation) -> PendingDecision {
    let mut continuation = Continuation::after(answer);
    continuation.context.controller = ALICE.into();
    PendingDecision {
        player_id: ALICE.into(),
        kind,
        prompt: "test decision".into(),
        continuation,
    }
}

fn set_pending(state: &mut GameState, kind: DecisionKind, answer: AnswerContinuation) {
    state.pending_decision = Some(pending(kind, answer));
}

fn lands_in_hand(state: &mut GameState, player_id: &str, count: usize) -> Vec<ObjectId> {
    (0..count)
        .map(|_| {
            in_hand(
                state,
                player_id,
                crate::engine::actions::tests_support::land(),
            )
        })
        .collect()
}

#[test]
fn yes_no_resolves_the_selected_branch() {
    let mut state = main_phase_game();
    set_pending(
        &mut state,
        DecisionKind::YesNo,
        AnswerContinuation::YesNo {
            yes: vec![Effect::GainLife {
                amount: Value::Constant(LIFE_GAIN),
                player: PlayerSpec::Controller,
            }],
            no: vec![Effect::LoseLife {
                amount: Value::Constant(LIFE_GAIN),
                player: PlayerSpec::Controller,
            }],
        },
    );

    resolve_choice(&mut state, ALICE, true).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAIN as i32);
    assert!(state.pending_decision.is_none());
}

#[test]
fn yes_no_rejects_an_answer_of_another_kind() {
    let mut state = main_phase_game();
    set_pending(
        &mut state,
        DecisionKind::YesNo,
        AnswerContinuation::Continue,
    );

    let result = resolve_choice(&mut state, ALICE, DecisionAnswer::Number(1));

    assert!(matches!(
        result,
        Err(crate::engine::actions::ActionError::Illegal(_))
    ));
    assert!(state.pending_decision.is_some());
}

#[test]
fn choose_number_enforces_the_bounds() {
    let mut state = main_phase_game();
    set_pending(
        &mut state,
        DecisionKind::ChooseNumber {
            min: NUMBER_MIN,
            max: NUMBER_MAX,
        },
        AnswerContinuation::Continue,
    );

    assert!(resolve_choice(&mut state, ALICE, DecisionAnswer::Number(OUTSIDE_NUMBER)).is_err());
    assert!(state.pending_decision.is_some());

    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(NUMBER_MAX)).unwrap();
    assert!(state.pending_decision.is_none());
}

#[test]
fn choose_objects_validates_legality_count_and_repeats() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 2);
    let legal = cards
        .iter()
        .copied()
        .map(SpellTarget::Object)
        .collect::<Vec<_>>();
    set_pending(
        &mut state,
        DecisionKind::ChooseObjects {
            min: COUNT,
            max: COUNT,
            legal,
            reveal_hidden: true,
            allow_repeats: false,
        },
        AnswerContinuation::Continue,
    );

    let repeated = vec![SpellTarget::Object(cards[0]), SpellTarget::Object(cards[0])];
    assert!(resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(repeated)).is_err());
    assert!(state.pending_decision.is_some());

    let too_many = cards
        .iter()
        .copied()
        .map(SpellTarget::Object)
        .collect::<Vec<_>>();
    assert!(resolve_choice(&mut state, ALICE, DecisionAnswer::Objects(too_many)).is_err());
    assert!(state.pending_decision.is_some());

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(cards[1])]),
    )
    .unwrap();
    assert!(state.pending_decision.is_none());
}

#[test]
fn choose_mode_resolves_only_the_chosen_effects() {
    let mut state = main_phase_game();
    let options = vec![
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
        Effect::GainLife {
            amount: Value::Constant(OTHER_LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
    ];
    set_pending(
        &mut state,
        DecisionKind::ChooseMode {
            min: COUNT,
            max: COUNT,
            options: vec!["one".into(), "five".into()],
        },
        AnswerContinuation::ChooseOptions {
            options: options.clone(),
        },
    );

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![1])).unwrap();

    assert_eq!(life(&state, ALICE), STARTING_LIFE + OTHER_LIFE_GAIN as i32);
}

#[test]
fn order_objects_requires_the_same_objects_in_a_new_order() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 2);
    set_pending(
        &mut state,
        DecisionKind::OrderObjects {
            objects: cards.clone(),
        },
        AnswerContinuation::Continue,
    );

    let mut wrong = cards.clone();
    wrong[0] = cards[1];
    assert!(resolve_choice(&mut state, ALICE, DecisionAnswer::Order(wrong)).is_err());
    assert!(state.pending_decision.is_some());

    let mut order = cards;
    order.reverse();
    resolve_choice(&mut state, ALICE, DecisionAnswer::Order(order)).unwrap();
    assert!(state.pending_decision.is_none());
}

#[test]
fn discard_effect_asks_the_controller_and_moves_the_chosen_card() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 2);
    let effect = Effect::Discard {
        count: Value::Constant(COUNT),
        player: PlayerSpec::Controller,
    };

    let spell = cast_and_resolve(&mut state, effect, vec![]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(matches!(
        &decision.kind,
        DecisionKind::ChooseObjects {
            min: COUNT,
            max: COUNT,
            reveal_hidden: true,
            ..
        }
    ));

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(cards[0])]),
    )
    .unwrap();

    assert!(graveyard(&state, ALICE).contains(&cards[0]));
    assert!(state.is_in_hand(ALICE, cards[1]));
    assert!(state.pending_decision.is_none());
    assert!(state.player_zones[ALICE].graveyard.contains(&spell));
}

#[test]
fn discard_effect_can_ask_a_target_player() {
    let mut state = main_phase_game();
    let bob_cards = lands_in_hand(&mut state, BOB, 2);
    let effect = Effect::Discard {
        count: Value::Constant(COUNT),
        player: PlayerSpec::TargetPlayer(0),
    };

    cast_and_resolve(&mut state, effect, vec![SpellTarget::Player(BOB.into())]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, BOB);

    resolve_choice(
        &mut state,
        BOB,
        DecisionAnswer::Objects(vec![SpellTarget::Object(bob_cards[1])]),
    )
    .unwrap();

    assert_eq!(graveyard(&state, BOB), vec![bob_cards[1]]);
    assert!(state.pending_decision.is_none());
}

#[test]
fn discard_with_no_more_cards_than_the_count_needs_no_decision() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 1);
    let effect = Effect::Discard {
        count: Value::Constant(2),
        player: PlayerSpec::Controller,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(graveyard(&state, ALICE).contains(&cards[0]));
}

#[test]
fn choose_effect_pauses_resolution_and_resumes_the_sequence() {
    let mut state = main_phase_game();
    let options = vec![
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
        Effect::GainLife {
            amount: Value::Constant(OTHER_LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
    ];
    let effect = Effect::Sequence(vec![
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
        Effect::Choose {
            count: COUNT,
            options,
        },
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
    ]);

    let spell = cast_and_resolve(&mut state, effect, vec![]).unwrap();
    assert!(matches!(
        state.pending_decision.as_ref().unwrap().kind,
        DecisionKind::ChooseMode { .. }
    ));
    assert_eq!(life(&state, ALICE), STARTING_LIFE + LIFE_GAIN as i32);

    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![1])).unwrap();

    assert_eq!(
        life(&state, ALICE),
        STARTING_LIFE + 2 * LIFE_GAIN as i32 + OTHER_LIFE_GAIN as i32
    );
    assert!(state.pending_decision.is_none());
    assert!(state.player_zones[ALICE].graveyard.contains(&spell));
}

#[test]
fn a_pending_decision_survives_a_serde_round_trip_and_replays_the_same() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 3);
    let effect = Effect::Sequence(vec![
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
        Effect::Discard {
            count: Value::Constant(COUNT),
            player: PlayerSpec::Controller,
        },
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAIN),
            player: PlayerSpec::Controller,
        },
    ]);
    cast_and_resolve(&mut state, effect, vec![]).unwrap();
    assert!(state.pending_decision.is_some());

    let saved = serde_json::to_string(&state).unwrap();
    let mut reloaded: GameState = serde_json::from_str(&saved).unwrap();
    assert!(reloaded.pending_decision.is_some());

    let answer = DecisionAnswer::Objects(vec![SpellTarget::Object(cards[2])]);
    resolve_choice(&mut state, ALICE, answer.clone()).unwrap();
    resolve_choice(&mut reloaded, ALICE, answer).unwrap();

    assert_eq!(
        serde_json::to_value(&state).unwrap(),
        serde_json::to_value(&reloaded).unwrap()
    );
    assert_eq!(life(&reloaded, ALICE), STARTING_LIFE + 2 * LIFE_GAIN as i32);
    assert!(reloaded.player_zones[ALICE].graveyard.contains(&cards[2]));
}

#[test]
fn the_answer_must_come_from_the_deciding_player() {
    let mut state = main_phase_game();
    set_pending(
        &mut state,
        DecisionKind::YesNo,
        AnswerContinuation::Continue,
    );

    assert_illegal(
        resolve_choice(&mut state, BOB, true),
        super::NOT_YOUR_CHOICE,
    );
    assert!(state.pending_decision.is_some());
}

#[test]
fn discard_answer_must_name_a_card_in_hand() {
    let mut state = main_phase_game();
    let cards = lands_in_hand(&mut state, ALICE, 2);
    let effect = Effect::Discard {
        count: Value::Constant(COUNT),
        player: PlayerSpec::Controller,
    };
    cast_and_resolve(&mut state, effect, vec![]).unwrap();

    let outside = in_hand(
        &mut state,
        BOB,
        crate::engine::actions::tests_support::land(),
    );
    let result = resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(outside)]),
    );

    assert!(result.is_err());
    assert!(state.pending_decision.is_some());
    assert!(!state.is_in_hand(ALICE, outside));
    assert!(state.is_in_hand(ALICE, cards[0]));
    assert!(state.is_in_hand(ALICE, cards[1]));
}

#[test]
fn every_player_discards_in_turn_order() {
    const CAROL: &str = "carol";
    let mut state = main_phase_game();
    state.add_player(crate::game::state::Player::new(CAROL, "Carol"));
    let alice_cards = lands_in_hand(&mut state, ALICE, 2);
    let bob_cards = lands_in_hand(&mut state, BOB, 2);
    let carol_cards = lands_in_hand(&mut state, CAROL, 2);
    let effect = Effect::Discard {
        count: Value::Constant(COUNT),
        player: PlayerSpec::Each,
    };

    cast_and_resolve(&mut state, effect, vec![]).unwrap();
    for (player_id, card) in [
        (ALICE, alice_cards[0]),
        (BOB, bob_cards[0]),
        (CAROL, carol_cards[0]),
    ] {
        assert_eq!(
            state.pending_decision.as_ref().unwrap().player_id,
            player_id
        );
        resolve_choice(
            &mut state,
            player_id,
            DecisionAnswer::Objects(vec![SpellTarget::Object(card)]),
        )
        .unwrap();
        assert!(graveyard(&state, player_id).contains(&card));
    }

    assert!(state.pending_decision.is_none());
}
