use crate::cards::tests_decklists::{
    entries, BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD,
};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::game::state::{GameState, Player};

pub(crate) const FIRST_SEAT: &str = "seat-1";
pub(crate) const SECOND_SEAT: &str = "seat-2";
pub(crate) const SEATS: [&str; 2] = [FIRST_SEAT, SECOND_SEAT];

type DeckList = &'static [(&'static str, u32)];

/// The frozen Modern lists in DECKS.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Deck {
    BorosEnergy,
    EldraziTron,
}

impl Deck {
    fn lists(self) -> (DeckList, DeckList) {
        match self {
            Deck::BorosEnergy => (&BOROS_MAIN, &BOROS_SIDEBOARD),
            Deck::EldraziTron => (&TRON_MAIN, &TRON_SIDEBOARD),
        }
    }
}

/// The deck of each seat, in lobby join order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Matchup {
    pub(crate) first: Deck,
    pub(crate) second: Deck,
}

/// Boros Energy against Eldrazi Tron from both seats, and both mirrors.
pub(crate) const MATCHUPS: [Matchup; 4] = [
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::EldraziTron,
    },
];

/// A lobby with both decks loaded through the deck loader, as `create_game`
/// and `join_game` load them. The game RNG starts from `seed`.
pub(crate) fn new_lobby(matchup: Matchup, seed: u64) -> GameState {
    let players = SEATS.iter().map(|seat| Player::new(*seat, *seat)).collect();
    let mut state = GameState::new(format!("soak-{seed}"), "soak", players, seed);
    for (seat, deck) in SEATS.into_iter().zip([matchup.first, matchup.second]) {
        let (main, sideboard) = deck.lists();
        load_deck(&mut state, seat, &entries(main)).expect("the frozen main deck loads");
        load_sideboard(&mut state, seat, &entries(sideboard)).expect("the frozen sideboard loads");
    }
    state
}
