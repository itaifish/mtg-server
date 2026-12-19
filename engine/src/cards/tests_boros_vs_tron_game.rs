use std::sync::LazyLock;

use super::tests_decklists::{entries, BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD};
use super::tests_greedy_player::{play_greedy_game, GreedyOutcome};
use super::tests_support::{ALICE, BOB};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::game::card::ObjectId;
use crate::game::phases_and_steps::Phase;
use crate::game::state::tests_helper::two_player_game;
use crate::game::state::{GameState, GameStatus};

type DeckList<'a> = &'a [(&'a str, u32)];

const TURN_CAP: u32 = 40;
const DECK_SIZE: usize = 60;
const SIDEBOARD_SIZE: usize = 15;

const BOROS_HAND: [&str; 7] = [
    "Plains",
    "Mountain",
    "Sacred Foundry",
    "Guide of Souls",
    "Ocelot Pride",
    "Ragavan, Nimble Pilferer",
    "Lightning Bolt",
];
const BOROS_TOP: [&str; 8] = [
    "Voice of Victory",
    "Plains",
    "Lightning Bolt",
    "Voice of Victory",
    "Galvanic Discharge",
    "Plains",
    "Seasoned Pyromancer",
    "Guide of Souls",
];

const TRON_HAND: [&str; 7] = [
    "Urza's Mine",
    "Urza's Power Plant",
    "Urza's Tower",
    "Mind Stone",
    "Karn, the Great Creator",
    "Thought-Knot Seer",
    "Expedition Map",
];
const TRON_TOP: [&str; 8] = [
    "Eldrazi Temple",
    "Ulamog, the Ceaseless Hunger",
    "Wastes",
    "Ugin, Eye of the Storms",
    "Urza's Tower",
    "Devourer of Destiny",
    "Ugin's Labyrinth",
    "Kozilek's Command",
];

/// Moves one library card named `name` out of `player`'s library.
fn take_from_library(state: &mut GameState, player: &str, name: &str) -> ObjectId {
    let library = &state.player_zones[player].library;
    let position = library
        .iter()
        .position(|id| state.objects[id].definition.name == name)
        .unwrap_or_else(|| panic!("{player}'s library has no {name}"));
    state
        .player_zones
        .get_mut(player)
        .unwrap()
        .library
        .remove(position)
}

/// Loads the frozen deck list, then deals `hand` from it and puts `top` on
/// top of the shuffled rest, so the first name of `top` is drawn first.
fn stacked_deck(
    state: &mut GameState,
    player: &str,
    deck: (DeckList, DeckList),
    hand: &[&str],
    top: &[&str],
) {
    let (main, sideboard) = deck;
    load_deck(state, player, &entries(main)).unwrap();
    load_sideboard(state, player, &entries(sideboard)).unwrap();
    for name in hand {
        let card = take_from_library(state, player, name);
        state
            .player_zones
            .get_mut(player)
            .unwrap()
            .hand
            .insert(card);
    }
    let stacked: Vec<ObjectId> = top
        .iter()
        .map(|name| take_from_library(state, player, name))
        .collect();
    let library = &mut state.player_zones.get_mut(player).unwrap().library;
    library.extend(stacked.into_iter().rev());
}

fn boros_versus_tron() -> GameState {
    let mut state = two_player_game();
    stacked_deck(
        &mut state,
        ALICE,
        (&BOROS_MAIN, &BOROS_SIDEBOARD),
        &BOROS_HAND,
        &BOROS_TOP,
    );
    stacked_deck(
        &mut state,
        BOB,
        (&TRON_MAIN, &TRON_SIDEBOARD),
        &TRON_HAND,
        &TRON_TOP,
    );
    state.phase = Phase::PrecombatMain;
    state
}

#[test]
fn stacked_decks_hold_the_frozen_lists() {
    let state = boros_versus_tron();
    for player in [ALICE, BOB] {
        let zones = &state.player_zones[player];
        assert_eq!(zones.library.len() + zones.hand.len(), DECK_SIZE);
        assert_eq!(zones.sideboard.len(), SIDEBOARD_SIZE);
    }
    let top = state.player_zones[ALICE].library.last().unwrap();
    assert_eq!(state.objects[top].definition.name, BOROS_TOP[0]);
}

/// The stacked game played to its end once, for the tests below to share.
static PLAYED: LazyLock<(GameState, GreedyOutcome)> = LazyLock::new(|| {
    let mut state = boros_versus_tron();
    let outcome = play_greedy_game(&mut state, TURN_CAP);
    (state, outcome)
});

/// CR 104.3: Boros Energy and Eldrazi Tron play through real turns with the
/// greedy driver until one player loses.
#[test]
fn boros_versus_tron_stacked_game_reaches_a_winner() {
    let (state, outcome) = &*PLAYED;

    assert_eq!(
        state.status,
        GameStatus::Finished,
        "no winner by turn {}: {outcome:?}, life {:?}",
        state.turn_number,
        [ALICE, BOB].map(|player| state.get_player(player).unwrap().life_total)
    );
    let losers: Vec<&str> = [ALICE, BOB]
        .into_iter()
        .filter(|player| state.get_player(player).unwrap().has_lost)
        .collect();
    assert_eq!(losers.len(), 1, "{outcome:?}");
    assert!(
        outcome.spells_cast > 0 && outcome.attacks > 0,
        "{outcome:?}"
    );
}

#[test]
fn boros_versus_tron_is_deterministic() {
    let (first, _) = &*PLAYED;
    let mut second = boros_versus_tron();
    play_greedy_game(&mut second, TURN_CAP);
    assert_eq!(first.turn_number, second.turn_number);
    assert_eq!(first.action_count, second.action_count);
    for player in [ALICE, BOB] {
        assert_eq!(
            first.get_player(player).unwrap().life_total,
            second.get_player(player).unwrap().life_total
        );
    }
}

/// The game store saves the state as JSON, so a state that cannot be written
/// as JSON fails every request on that game.
#[test]
fn boros_versus_tron_state_is_stored_as_json_before_and_after_the_game() {
    serde_json::to_value(boros_versus_tron()).unwrap();
    let (state, _) = &*PLAYED;
    let stored = serde_json::to_value(state).unwrap();
    let restored: GameState = serde_json::from_value(stored).unwrap();
    assert_eq!(restored.turn_number, state.turn_number);
}
