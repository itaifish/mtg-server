use std::collections::BTreeSet;
use std::sync::LazyLock;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::cards::tests_decklists::{entries, DeckList, PRESET_DECKS};
use crate::deck::loader::{load_deck, load_sideboard};
use crate::game::state::{GameState, Player};

use super::coverage::Line;
use super::guests::add_guests;
use super::list_lobby::SeatList;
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

/// The frozen Modern lists in DECKS.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deck {
    BorosEnergy,
    EldraziTron,
    PinnacleAffinity,
    RakdosDelirium,
    AzoriusControl,
    IzzetProwess,
    EsperBlink,
    DimirControl,
    RubyStorm,
    AmuletTitan,
    LivingEnd,
    InstantReanimator,
    DomainZoo,
    ChordToolbox,
    EsperControl,
    BorosPonza,
    AllosaurusCombo,
    LandlessBelcher,
    GruulValakut,
    Burn,
    GrixisReanimator,
    EldraziAggro,
    EsperGoryos,
}

/// The name of each deck in the environment variables of the soak tests.
pub const DECK_NAMES: [(&str, Deck); 23] = [
    ("boros", Deck::BorosEnergy),
    ("tron", Deck::EldraziTron),
    ("affinity", Deck::PinnacleAffinity),
    ("rakdos", Deck::RakdosDelirium),
    ("control", Deck::AzoriusControl),
    ("prowess", Deck::IzzetProwess),
    ("blink", Deck::EsperBlink),
    ("dimir", Deck::DimirControl),
    ("storm", Deck::RubyStorm),
    ("amulet", Deck::AmuletTitan),
    ("living-end", Deck::LivingEnd),
    ("reanimator", Deck::InstantReanimator),
    ("domain", Deck::DomainZoo),
    ("toolbox", Deck::ChordToolbox),
    ("esper", Deck::EsperControl),
    ("ponza", Deck::BorosPonza),
    ("allosaurus", Deck::AllosaurusCombo),
    ("belcher", Deck::LandlessBelcher),
    ("valakut", Deck::GruulValakut),
    ("burn", Deck::Burn),
    ("grixis", Deck::GrixisReanimator),
    ("eldrazi", Deck::EldraziAggro),
    ("goryos", Deck::EsperGoryos),
];

impl Deck {
    #[cfg(test)]
    pub(crate) const ALL: [Deck; 7] = [
        Deck::BorosEnergy,
        Deck::EldraziTron,
        Deck::PinnacleAffinity,
        Deck::RakdosDelirium,
        Deck::AzoriusControl,
        Deck::IzzetProwess,
        Deck::EsperBlink,
    ];

    pub fn named(name: &str) -> Option<Self> {
        DECK_NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, deck)| *deck)
    }

    pub fn name(self) -> &'static str {
        DECK_NAMES
            .iter()
            .find(|(_, deck)| *deck == self)
            .map_or("", |(name, _)| name)
    }

    /// The `id` of the deck in `presetDecks.json`.
    pub fn preset_id(self) -> &'static str {
        match self {
            Deck::BorosEnergy => "boros-energy",
            Deck::EldraziTron => "eldrazi-tron",
            Deck::PinnacleAffinity => "pinnacle-affinity",
            Deck::RakdosDelirium => "rakdos-delirium",
            Deck::AzoriusControl => "azorius-control",
            Deck::IzzetProwess => "izzet-prowess",
            Deck::EsperBlink => "esper-blink",
            Deck::DimirControl => "dimir-control",
            Deck::RubyStorm => "ruby-storm",
            Deck::AmuletTitan => "amulet-titan",
            Deck::LivingEnd => "living-end",
            Deck::InstantReanimator => "instant-reanimator",
            Deck::DomainZoo => "domain-zoo",
            Deck::ChordToolbox => "chord-toolbox",
            Deck::EsperControl => "esper-control",
            Deck::BorosPonza => "boros-ponza",
            Deck::AllosaurusCombo => "allosaurus-combo",
            Deck::LandlessBelcher => "landless-belcher",
            Deck::GruulValakut => "gruul-valakut",
            Deck::Burn => "burn",
            Deck::GrixisReanimator => "grixis-reanimator",
            Deck::EldraziAggro => "eldrazi-aggro",
            Deck::EsperGoryos => "esper-goryos",
        }
    }

    /// The frozen list as explicit entries, for `new_lobby_with_lists`.
    pub fn seat_list(self) -> SeatList {
        let (main, sideboard) = self.lists();
        SeatList {
            main: entries(main),
            sideboard: entries(sideboard),
        }
    }

    fn lists(self) -> (DeckList, DeckList) {
        let id = self.preset_id();
        let preset = PRESET_DECKS
            .iter()
            .find(|deck| deck.id == id)
            .unwrap_or_else(|| panic!("presetDecks.json has no deck {id}"));
        (&preset.main, &preset.sideboard)
    }
}

/// The deck of each seat, in lobby join order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Matchup {
    pub first: Deck,
    pub second: Deck,
}

/// Every ordered pair of the decks in `DECK_NAMES`, mirrors included.
#[cfg(test)]
pub(crate) fn every_deck_pair() -> Vec<Matchup> {
    DECK_NAMES
        .iter()
        .flat_map(|(_, first)| {
            DECK_NAMES.iter().map(|(_, second)| Matchup {
                first: *first,
                second: *second,
            })
        })
        .collect()
}

/// The matchups a deck added to the soak: the deck against each deck before
/// it in `DECK_NAMES` from both seats, then the mirror.
pub(crate) fn matchups_with_earlier(deck: Deck) -> Vec<Matchup> {
    let earlier = DECK_NAMES
        .iter()
        .map(|(_, earlier)| *earlier)
        .take_while(|earlier| *earlier != deck);
    earlier
        .flat_map(|earlier| {
            [
                Matchup {
                    first: deck,
                    second: earlier,
                },
                Matchup {
                    first: earlier,
                    second: deck,
                },
            ]
        })
        .chain([Matchup {
            first: deck,
            second: deck,
        }])
        .collect()
}

/// `MATCHUPS` opens with these four in this order, and tests pick games by
/// position (`MATCHUPS[0]` is Boros Energy on the play against Eldrazi Tron).
const FIRST_TWO_DECKS: [Matchup; 4] = [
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

/// Every pair of the first six decks from both seats, and every mirror.
pub static MATCHUPS: LazyLock<Vec<Matchup>> = LazyLock::new(|| {
    FIRST_TWO_DECKS
        .into_iter()
        .chain(
            [
                Deck::PinnacleAffinity,
                Deck::RakdosDelirium,
                Deck::AzoriusControl,
                Deck::IzzetProwess,
            ]
            .into_iter()
            .flat_map(matchups_with_earlier),
        )
        .collect()
});

macro_rules! deck_matchups {
    ($($name:ident: $deck:ident,)*) => {
        $(
            pub static $name: LazyLock<Vec<Matchup>> =
                LazyLock::new(|| matchups_with_earlier(Deck::$deck));
        )*
    };
}

// The matchups each later deck added to the soak.
deck_matchups! {
    PROWESS_MATCHUPS: IzzetProwess,
    BLINK_MATCHUPS: EsperBlink,
    RAKDOS_MATCHUPS: RakdosDelirium,
    CONTROL_MATCHUPS: AzoriusControl,
    DIMIR_MATCHUPS: DimirControl,
    STORM_MATCHUPS: RubyStorm,
    AMULET_MATCHUPS: AmuletTitan,
    LIVING_END_MATCHUPS: LivingEnd,
    REANIMATOR_MATCHUPS: InstantReanimator,
    DOMAIN_MATCHUPS: DomainZoo,
    TOOLBOX_MATCHUPS: ChordToolbox,
    ESPER_MATCHUPS: EsperControl,
    PONZA_MATCHUPS: BorosPonza,
    ALLOSAURUS_MATCHUPS: AllosaurusCombo,
    BELCHER_MATCHUPS: LandlessBelcher,
    VALAKUT_MATCHUPS: GruulValakut,
    BURN_MATCHUPS: Burn,
    GRIXIS_MATCHUPS: GrixisReanimator,
    ELDRAZI_MATCHUPS: EldraziAggro,
    GORYOS_MATCHUPS: EsperGoryos,
}

/// Every card name the soak plays from the frozen lists, sideboards
/// included.
pub(crate) fn listed_cards() -> BTreeSet<&'static str> {
    DECK_NAMES
        .iter()
        .flat_map(|(_, deck)| {
            let (main, sideboard) = deck.lists();
            main.iter().chain(sideboard)
        })
        .map(|(name, _)| *name)
        .collect()
}

/// A lobby and what the extended style changed in its decks.
pub struct Lobby {
    pub state: GameState,
    pub(crate) lines: Vec<Line>,
}

/// A game with both seats and no cards. The game RNG starts from `seed`.
pub(crate) fn lobby_state(seed: u64) -> GameState {
    let players = SEATS.iter().map(|seat| Player::new(*seat, *seat)).collect();
    GameState::new(format!("soak-{seed}"), "soak", players, seed)
}

/// A lobby with both decks loaded through the deck loader, as `create_game`
/// and `join_game` load them. The game RNG starts from `seed`.
pub fn new_lobby(matchup: Matchup, seed: u64, style: Style) -> Lobby {
    let mut state = lobby_state(seed);
    let mut setup = ChaCha8Rng::seed_from_u64(seed ^ SETUP_STREAM);
    let mut lines = vec![];
    for (seat, deck) in SEATS.into_iter().zip([matchup.first, matchup.second]) {
        let (main, sideboard) = deck.lists();
        let extended = style.is_extended();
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
