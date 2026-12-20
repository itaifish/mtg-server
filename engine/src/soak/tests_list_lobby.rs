use super::list_lobby::{new_lobby_with_lists, ListLobbyError, SeatList};
use super::matchup::{new_lobby, Deck, Matchup, FIRST_SEAT, SECOND_SEAT};
use super::style::Style;
use crate::cards::tests_decklists::{entries, PRESET_DECKS};
use crate::deck::bot_list::BOT_LIST_MAX_ENTRIES;
use crate::deck::tests_bot_list::singletons;
use crate::deck::validation::DeckError;
use crate::game::state::GameState;

const SEED: u64 = 17;
const STORM: &str = "ruby-storm";
const GORYOS: &str = "esper-goryos";
const MODERN: &str = "Modern";
const MAIN_DECK_SIZE: u32 = 60;
const SIDEBOARD_SIZE: usize = 15;
const BEARS: &str = "Grizzly Bears";
const RUNECLAW: &str = "Runeclaw Bear";
const FOREST: &str = "Forest";

fn preset(slug: &str) -> SeatList {
    let deck = PRESET_DECKS
        .iter()
        .find(|deck| deck.id == slug)
        .unwrap_or_else(|| panic!("presetDecks.json has {slug}"));
    SeatList {
        main: entries(&deck.main),
        sideboard: entries(&deck.sideboard),
    }
}

fn names(state: &GameState, ids: impl Iterator<Item = u64>) -> Vec<String> {
    ids.map(|id| state.objects[&id].definition.name.clone())
        .collect()
}

fn library(state: &GameState, seat: &str) -> Vec<String> {
    names(state, state.player_zones[seat].library.iter().copied())
}

fn sideboard(state: &GameState, seat: &str) -> Vec<String> {
    names(state, state.player_zones[seat].sideboard.iter().copied())
}

/// Sixty cards no preset plays: two bears, then Forests.
fn bears_list() -> SeatList {
    SeatList {
        main: entries(&[(BEARS, 4), (RUNECLAW, 4), (FOREST, MAIN_DECK_SIZE - 8)]),
        sideboard: vec![],
    }
}

#[test]
fn preset_lists_load_like_the_classic_preset_lobby() {
    let lists = [preset(STORM), preset(GORYOS)];
    let lobby = new_lobby_with_lists([&lists[0], &lists[1]], SEED).expect("both presets are legal");
    let classic = new_lobby(
        Matchup {
            first: Deck::RubyStorm,
            second: Deck::EsperGoryos,
        },
        SEED,
        Style::Classic,
    );
    for seat in [FIRST_SEAT, SECOND_SEAT] {
        assert_eq!(library(&lobby.state, seat), library(&classic.state, seat));
        assert_eq!(
            sideboard(&lobby.state, seat),
            sideboard(&classic.state, seat)
        );
        assert_eq!(
            library(&lobby.state, seat).len(),
            usize::try_from(MAIN_DECK_SIZE).expect("small")
        );
        assert_eq!(sideboard(&lobby.state, seat).len(), SIDEBOARD_SIZE);
    }
    assert!(lobby.lines.is_empty());
}

#[test]
fn a_list_no_preset_plays_loads() {
    let bears = bears_list();
    let lobby = new_lobby_with_lists([&bears, &bears], SEED).expect("the bears list is legal");
    let cards = library(&lobby.state, SECOND_SEAT);
    assert_eq!(cards.iter().filter(|name| *name == BEARS).count(), 4);
    assert_eq!(cards.iter().filter(|name| *name == RUNECLAW).count(), 4);
    assert!(sideboard(&lobby.state, SECOND_SEAT).is_empty());
}

#[test]
fn a_short_main_deck_is_rejected_with_its_seat() {
    let short = SeatList {
        main: entries(&[(BEARS, 4), (FOREST, MAIN_DECK_SIZE - 5)]),
        sideboard: vec![],
    };
    let legal = bears_list();
    let error = new_lobby_with_lists([&legal, &short], SEED).err();
    assert_eq!(
        error,
        Some(ListLobbyError::Illegal {
            seat: SECOND_SEAT,
            source: DeckError::MainDeckTooSmall {
                format: MODERN,
                min: MAIN_DECK_SIZE,
                count: MAIN_DECK_SIZE - 1,
            },
        })
    );
}

#[test]
fn sideboard_copies_count_toward_the_copy_limit() {
    let mut list = bears_list();
    list.sideboard = entries(&[(BEARS, 1)]);
    let error = new_lobby_with_lists([&list, &bears_list()], SEED).err();
    assert!(
        matches!(
            error,
            Some(ListLobbyError::Illegal {
                seat: FIRST_SEAT,
                source: DeckError::TooManyCopies { .. },
            })
        ),
        "{error:?}"
    );
}

#[test]
fn an_unknown_card_is_rejected_before_any_card_loads() {
    let mut list = bears_list();
    list.main.extend(entries(&[("Not A Card", 1)]));
    let error = new_lobby_with_lists([&list, &bears_list()], SEED).err();
    assert!(
        matches!(
            error,
            Some(ListLobbyError::Illegal {
                source: DeckError::UnknownCard { .. },
                ..
            })
        ),
        "{error:?}"
    );
}

#[test]
fn a_legal_list_wider_than_a_bot_reads_never_starts_a_game() {
    let wide = SeatList {
        main: singletons(BOT_LIST_MAX_ENTRIES),
        sideboard: vec![],
    };
    let result = new_lobby_with_lists([&wide, &bears_list()], SEED);
    assert!(matches!(
        result,
        Err(ListLobbyError::TooWide { seat: FIRST_SEAT, entries, max })
            if entries == BOT_LIST_MAX_ENTRIES + 1 && max == BOT_LIST_MAX_ENTRIES
    ));
}

#[test]
fn a_preset_seat_list_is_its_frozen_list() {
    assert_eq!(Deck::RubyStorm.seat_list(), preset(STORM));
}
