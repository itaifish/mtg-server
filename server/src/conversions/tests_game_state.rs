use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, GameStatus, PendingDecision,
};
use mtg_server_sdk::model as api;

use super::game_state_output;
use super::tests_support::{add_permanent, ALICE, BOB};

const UNKNOWN_PLAYER: &str = "carol";

struct Fixture {
    state: GameState,
    alice_card: i64,
    bob_card: i64,
}

fn game_with_one_card_in_each_hand() -> Fixture {
    let mut state = two_player_game();
    let alice_card = add_to_hand(&mut state, "Lightning Bolt", ALICE) as i64;
    let bob_card = add_to_hand(&mut state, "Grizzly Bears", BOB) as i64;
    Fixture {
        state,
        alice_card,
        bob_card,
    }
}

fn hand_ids(hand: Option<Vec<api::CardInfo>>) -> Option<Vec<i64>> {
    hand.map(|cards| cards.iter().map(|card| card.object_id).collect())
}

#[test]
fn viewer_gets_only_the_viewers_hand() {
    let fixture = game_with_one_card_in_each_hand();

    let alice_view = game_state_output(&fixture.state, Some(ALICE));
    let bob_view = game_state_output(&fixture.state, Some(BOB));

    assert_eq!(hand_ids(alice_view.hand), Some(vec![fixture.alice_card]));
    assert_eq!(hand_ids(bob_view.hand), Some(vec![fixture.bob_card]));
}

#[test]
fn caller_without_a_player_gets_no_hand() {
    let fixture = game_with_one_card_in_each_hand();

    let view = game_state_output(&fixture.state, None);

    assert_eq!(view.hand, None);
}

#[test]
fn viewer_who_is_not_in_the_game_gets_no_hand() {
    let fixture = game_with_one_card_in_each_hand();

    let view = game_state_output(&fixture.state, Some(UNKNOWN_PLAYER));

    assert_eq!(view.hand, None);
}

#[test]
fn every_view_shows_hand_sizes_but_no_other_hand_card() {
    let fixture = game_with_one_card_in_each_hand();

    for viewer in [None, Some(ALICE)] {
        let view = game_state_output(&fixture.state, viewer);

        let sizes: Vec<i32> = view.players.iter().map(|p| p.hand_size).collect();
        assert_eq!(sizes, [1, 1]);

        let public_cards = view
            .exile
            .into_iter()
            .chain(view.command)
            .flatten()
            .chain(view.graveyards.into_iter().flatten().flat_map(|g| g.cards))
            .map(|card| card.object_id)
            .chain(
                view.battlefield
                    .into_iter()
                    .flatten()
                    .map(|permanent| permanent.object_id),
            )
            .collect::<Vec<_>>();
        assert!(!public_cards.contains(&fixture.bob_card));
        assert!(!public_cards.contains(&fixture.alice_card));
    }
}

#[test]
fn mana_cost_is_sent_in_cr_notation() {
    let mut state = two_player_game();
    add_to_hand(&mut state, "Grizzly Bears", ALICE);
    add_to_hand(&mut state, "Forest", ALICE);

    let hand = game_state_output(&state, Some(ALICE)).hand.unwrap();

    let bears = hand.iter().find(|c| c.name == "Grizzly Bears").unwrap();
    assert_eq!(
        bears.mana_cost.as_deref(),
        Some(&["{1}".to_string(), "{G}".to_string()][..])
    );
    assert_eq!(bears.mana_value, 2);
    let forest = hand.iter().find(|c| c.name == "Forest").unwrap();
    assert_eq!(forest.mana_cost, None);
    assert_eq!(forest.mana_value, 0);
}

#[test]
fn permanent_reports_its_controller() {
    let mut state = two_player_game();
    let forest = add_permanent(&mut state, BOB, "Forest");

    let battlefield = game_state_output(&state, None).battlefield.unwrap();

    assert_eq!(battlefield.len(), 1);
    assert_eq!(battlefield[0].object_id, forest as i64);
    assert_eq!(battlefield[0].controller, BOB);
    assert_eq!(battlefield[0].owner, BOB);
}

#[test]
fn priority_and_active_player_are_sent_only_while_the_game_runs() {
    let mut state = two_player_game();

    let running = game_state_output(&state, None);
    assert_eq!(running.priority_player_id.as_deref(), Some(ALICE));
    assert_eq!(running.active_player_id.as_deref(), Some(ALICE));

    state.status = GameStatus::WaitingForPlayers;
    let lobby = game_state_output(&state, None);
    assert_eq!(lobby.priority_player_id, None);
    assert_eq!(lobby.active_player_id, None);
}

fn decision_for(player_id: &str, kind: DecisionKind) -> PendingDecision {
    PendingDecision {
        player_id: player_id.into(),
        kind,
        prompt: "choose".into(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    }
}

#[test]
fn pending_decision_is_only_sent_to_the_deciding_player() {
    let fixture = game_with_one_card_in_each_hand();
    let mut state = fixture.state;
    state.pending_decision = Some(decision_for(
        ALICE,
        DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal: vec![
                SpellTarget::Object(fixture.alice_card as u64),
                SpellTarget::Object(fixture.bob_card as u64),
            ],
            reveal_hidden: true,
            allow_repeats: false,
        },
    ));

    let alice_view = game_state_output(&state, Some(ALICE));
    let bob_view = game_state_output(&state, Some(BOB));
    let anonymous = game_state_output(&state, None);

    let decision = alice_view.pending_decision.unwrap();
    let cards = decision.decision.as_choose_objects().unwrap().cards.clone();
    let card_ids: Vec<i64> = cards.iter().map(|card| card.object_id).collect();
    assert_eq!(decision.player_id, ALICE);
    assert_eq!(card_ids, vec![fixture.alice_card, fixture.bob_card]);
    assert!(bob_view.pending_decision.is_none());
    assert!(anonymous.pending_decision.is_none());
}

#[test]
fn hidden_zone_cards_are_named_only_when_the_decision_reveals_them() {
    let fixture = game_with_one_card_in_each_hand();
    let mut state = fixture.state;
    state.pending_decision = Some(decision_for(
        ALICE,
        DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal: vec![SpellTarget::Object(fixture.bob_card as u64)],
            reveal_hidden: false,
            allow_repeats: false,
        },
    ));

    let decision = game_state_output(&state, Some(ALICE))
        .pending_decision
        .unwrap();
    let objects = decision.decision.as_choose_objects().unwrap();

    assert_eq!(objects.legal_targets.len(), 1);
    assert!(objects.cards.is_empty());
}
