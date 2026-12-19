use crate::deck::loader::{load_deck, DeckEntry};
use crate::engine::actions::pregame::{choose_first_player, keep_hand, mulligan};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::phases_and_steps::Phase;
use crate::game::state::tests_helper::{add_to_hand, stack_library, two_player_game};
use crate::game::state::{GameState, GameStatus, Player};

const SEED: u64 = 7;
const MIXED_DECK: [(&str, u32); 4] = [
    ("Plains", 10),
    ("Mountain", 10),
    ("Savannah Lions", 10),
    ("Lightning Bolt", 10),
];

fn seeded_game_after_mulligan(seed: u64) -> GameState {
    let mut state = GameState::new(
        "game1",
        "Test Game",
        vec![Player::new("alice", "Alice"), Player::new("bob", "Bob")],
        seed,
    );
    let deck: Vec<DeckEntry> = MIXED_DECK
        .iter()
        .map(|&(name, count)| DeckEntry {
            card_name: name.into(),
            count,
        })
        .collect();
    load_deck(&mut state, "alice", &deck).unwrap();
    load_deck(&mut state, "bob", &deck).unwrap();
    state.status = GameStatus::ChoosingPlayOrder;
    state.play_order_chooser = Some("alice".into());
    choose_first_player(&mut state, "alice", "alice").unwrap();
    mulligan(&mut state, "alice").unwrap();
    mulligan(&mut state, "alice").unwrap();
    state
}

fn zone_names(state: &GameState, ids: impl IntoIterator<Item = u64>) -> Vec<String> {
    ids.into_iter()
        .map(|id| state.objects[&id].definition.name.clone())
        .collect()
}

#[test]
fn same_seed_and_actions_reproduce_the_game() {
    let first = seeded_game_after_mulligan(SEED);
    for _ in 0..20 {
        let replay = seeded_game_after_mulligan(SEED);
        for player in ["alice", "bob"] {
            let (a, b) = (&first.player_zones[player], &replay.player_zones[player]);
            assert_eq!(a.library, b.library, "{player} library diverged");
            assert_eq!(a.hand, b.hand, "{player} hand diverged");
        }
    }
}

#[test]
fn legal_actions_list_cards_in_object_id_order() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let lands: Vec<u64> = (0..5)
        .map(|_| add_to_hand(&mut state, "Forest", "alice"))
        .collect();

    let offered: Vec<u64> = for_player(&state, "alice")
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::PlayLand { object_id } => Some(object_id),
            _ => None,
        })
        .collect();

    assert_eq!(offered, lands);
}

#[test]
fn stacked_library_draws_top_to_bottom() {
    let mut state = two_player_game();
    let stacked = ["Mountain", "Lightning Bolt", "Savannah Lions"];
    stack_library(&mut state, "alice", &stacked);

    for name in stacked {
        let drawn_before = state.player_zones["alice"].hand.clone();
        assert!(state.draw_card("alice"));
        let drawn: Vec<u64> = state.player_zones["alice"]
            .hand
            .difference(&drawn_before)
            .copied()
            .collect();
        assert_eq!(zone_names(&state, drawn), vec![name.to_string()]);
    }
    assert!(!state.draw_card("alice"));
}

#[test]
fn keep_hand_after_stacked_draw_bottoms_the_chosen_card() {
    let mut state = two_player_game();
    state.status = GameStatus::ResolvingMulligans;
    state
        .get_player_mut("alice")
        .unwrap()
        .pregame
        .mulligan_count = 1;
    let ids = stack_library(&mut state, "alice", &["Plains", "Lightning Bolt"]);
    state.draw_card("alice");
    state.draw_card("alice");

    keep_hand(&mut state, "alice", &[ids[1]]).unwrap();

    assert_eq!(state.player_zones["alice"].library, vec![ids[1]]);
    assert_eq!(
        zone_names(&state, state.player_zones["alice"].hand.clone()),
        ["Plains"]
    );
}
