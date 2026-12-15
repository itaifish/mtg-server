use std::collections::BTreeSet;
use std::sync::LazyLock;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::cards::tests_decklists::{
    entries, AFFINITY_MAIN, AFFINITY_SIDEBOARD, BOROS_MAIN, BOROS_SIDEBOARD, TRON_MAIN,
    TRON_SIDEBOARD,
};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::game::state::{GameState, Player};

use super::coverage::Line;
use super::guests::add_guests;
use super::sideboarding::sideboarded;
use super::style::Style;

/// Mixed into the game seed so the deck changes, the bot and the shuffles
/// draw from different streams.
const SETUP_STREAM: u64 = 0x5E70_0DEC;
const SIDEBOARDED_CHANCE: f64 = 0.5;
const GUEST_CHANCE: f64 = 0.5;

pub(crate) const FIRST_SEAT: &str = "seat-1";
pub(crate) const SECOND_SEAT: &str = "seat-2";
pub(crate) const SEATS: [&str; 2] = [FIRST_SEAT, SECOND_SEAT];

type DeckList = &'static [(&'static str, u32)];

/// The cards of a frozen list the registry does not hold yet, each with the
/// card the soak plays in its place. A basic land keeps the deck at 60.
pub(crate) const STAND_INS: [(&str, &str); 1] = [("Salvage Titan", "Island")];

/// The Affinity main deck with the stand-ins in place.
static AFFINITY_SOAK_MAIN: LazyLock<Vec<(&'static str, u32)>> =
    LazyLock::new(|| with_stand_ins(&AFFINITY_MAIN));

pub(crate) fn with_stand_ins(list: DeckList) -> Vec<(&'static str, u32)> {
    let mut playable: Vec<(&'static str, u32)> = vec![];
    for (name, count) in list {
        let name = STAND_INS
            .iter()
            .find(|(missing, _)| missing == name)
            .map_or(*name, |(_, stand_in)| *stand_in);
        match playable.iter_mut().find(|(listed, _)| *listed == name) {
            Some((_, total)) => *total += count,
            None => playable.push((name, *count)),
        }
    }
    playable
}

/// The frozen Modern lists in DECKS.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Deck {
    BorosEnergy,
    EldraziTron,
    PinnacleAffinity,
}

impl Deck {
    fn lists(self) -> (DeckList, DeckList) {
        match self {
            Deck::BorosEnergy => (&BOROS_MAIN, &BOROS_SIDEBOARD),
            Deck::EldraziTron => (&TRON_MAIN, &TRON_SIDEBOARD),
            Deck::PinnacleAffinity => (AFFINITY_SOAK_MAIN.as_slice(), &AFFINITY_SIDEBOARD),
        }
    }
}

/// The deck of each seat, in lobby join order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Matchup {
    pub(crate) first: Deck,
    pub(crate) second: Deck,
}

/// Every pair of decks from both seats, and every mirror.
pub(crate) const MATCHUPS: [Matchup; 9] = [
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
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::PinnacleAffinity,
    },
];

/// Every card name the soak plays from the frozen lists, sideboards
/// included.
pub(crate) fn listed_cards() -> BTreeSet<&'static str> {
    [
        &BOROS_MAIN[..],
        &BOROS_SIDEBOARD[..],
        &TRON_MAIN[..],
        &TRON_SIDEBOARD[..],
        AFFINITY_SOAK_MAIN.as_slice(),
        &AFFINITY_SIDEBOARD[..],
    ]
    .into_iter()
    .flatten()
    .map(|(name, _)| *name)
    .collect()
}

/// A lobby and what the extended style changed in its decks.
pub(crate) struct Lobby {
    pub(crate) state: GameState,
    pub(crate) lines: Vec<Line>,
}

/// A lobby with both decks loaded through the deck loader, as `create_game`
/// and `join_game` load them. The game RNG starts from `seed`.
pub(crate) fn new_lobby(matchup: Matchup, seed: u64, style: Style) -> Lobby {
    let players = SEATS.iter().map(|seat| Player::new(*seat, *seat)).collect();
    let mut state = GameState::new(format!("soak-{seed}"), "soak", players, seed);
    let mut setup = ChaCha8Rng::seed_from_u64(seed ^ SETUP_STREAM);
    let mut lines = vec![];
    for (seat, deck) in SEATS.into_iter().zip([matchup.first, matchup.second]) {
        let (main, sideboard) = deck.lists();
        let extended = style == Style::Extended;
        let (main, sideboard) = if extended && setup.gen_bool(SIDEBOARDED_CHANCE) {
            lines.push(Line::SideboardedDeck);
            sideboarded(&mut setup, main, sideboard)
        } else {
            (entries(main), entries(sideboard))
        };
        load_deck(&mut state, seat, &main).expect("the main deck loads");
        load_sideboard(&mut state, seat, &sideboard).expect("the sideboard loads");
        if extended && setup.gen_bool(GUEST_CHANCE) {
            lines.push(Line::GuestCards);
            add_guests(&mut state, seat);
        }
    }
    Lobby { state, lines }
}
