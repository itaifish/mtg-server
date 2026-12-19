use mtg_engine::game::state::tests_helper::two_player_game;
use mtg_engine::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};
use mtg_server_sdk::model as api;

use super::game_state_output;
use super::tests_support::{ALICE, BOB};

const SECRET_PROMPT: &str = "Put Griselbrand into your hand?";

fn bob_decides(kind: DecisionKind) -> GameState {
    let mut state = two_player_game();
    state.pending_decision = Some(PendingDecision {
        player_id: BOB.into(),
        kind,
        prompt: SECRET_PROMPT.into(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    });
    state
}

#[test]
fn the_waiting_player_sees_who_decides_and_the_kind_of_decision() {
    let state = bob_decides(DecisionKind::YesNo);

    let alice_view = game_state_output(&state, Some(ALICE));

    assert!(alice_view.pending_decision.is_none());
    assert_eq!(
        alice_view.awaiting_decision,
        Some(api::AwaitingDecisionInfo {
            player_id: BOB.into(),
            kind: api::DecisionKind::YesNo,
        })
    );
}

#[test]
fn the_deciding_player_and_a_viewer_without_a_token_see_it_too() {
    let state = bob_decides(DecisionKind::YesNo);

    for viewer in [Some(BOB), None] {
        let view = game_state_output(&state, viewer);
        assert_eq!(view.awaiting_decision.unwrap().player_id, BOB);
    }
}

#[test]
fn each_decision_kind_has_its_api_kind() {
    let kinds = [
        (DecisionKind::YesNo, api::DecisionKind::YesNo),
        (
            DecisionKind::ChooseObjects {
                min: 1,
                max: 1,
                legal: vec![],
                reveal_hidden: false,
                allow_repeats: false,
            },
            api::DecisionKind::ChooseObjects,
        ),
        (
            DecisionKind::ChooseNumber { min: 0, max: 1 },
            api::DecisionKind::ChooseNumber,
        ),
        (
            DecisionKind::ChooseMode {
                min: 1,
                max: 1,
                options: vec![SECRET_PROMPT.into()],
            },
            api::DecisionKind::ChooseMode,
        ),
        (
            DecisionKind::OrderObjects { objects: vec![] },
            api::DecisionKind::OrderObjects,
        ),
    ];
    for (kind, expected) in kinds {
        let state = bob_decides(kind);
        let view = game_state_output(&state, Some(ALICE));
        assert_eq!(view.awaiting_decision.unwrap().kind, expected);
    }
}

#[test]
fn a_game_that_waits_on_no_decision_has_none() {
    let state = two_player_game();

    assert!(game_state_output(&state, Some(ALICE))
        .awaiting_decision
        .is_none());
}
