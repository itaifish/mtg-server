use std::collections::BTreeSet;

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::cards::tests_decklists::{
    entries, AFFINITY_MAIN, AFFINITY_SIDEBOARD, ALLOSAURUS_MAIN, ALLOSAURUS_SIDEBOARD, AMULET_MAIN,
    AMULET_SIDEBOARD, BELCHER_MAIN, BELCHER_SIDEBOARD, BLINK_MAIN, BLINK_SIDEBOARD, BOROS_MAIN,
    BOROS_SIDEBOARD, BURN_MAIN, BURN_SIDEBOARD, CONTROL_MAIN, CONTROL_SIDEBOARD, DIMIR_MAIN,
    DIMIR_SIDEBOARD, DOMAIN_MAIN, DOMAIN_SIDEBOARD, ELDRAZI_MAIN, ELDRAZI_SIDEBOARD, ESPER_MAIN,
    ESPER_SIDEBOARD, GRIXIS_MAIN, GRIXIS_SIDEBOARD, LIVING_END_MAIN, LIVING_END_SIDEBOARD,
    PONZA_MAIN, PONZA_SIDEBOARD, PROWESS_MAIN, PROWESS_SIDEBOARD, RAKDOS_MAIN, RAKDOS_SIDEBOARD,
    REANIMATOR_MAIN, REANIMATOR_SIDEBOARD, STORM_MAIN, STORM_SIDEBOARD, TOOLBOX_MAIN,
    TOOLBOX_SIDEBOARD, TRON_MAIN, TRON_SIDEBOARD, VALAKUT_MAIN, VALAKUT_SIDEBOARD,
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

/// The frozen Modern lists in DECKS.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Deck {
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
}

/// The name of each deck in the environment variables of the soak tests.
const DECK_NAMES: [(&str, Deck); 22] = [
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
];

impl Deck {
    pub(crate) const ALL: [Deck; 7] = [
        Deck::BorosEnergy,
        Deck::EldraziTron,
        Deck::PinnacleAffinity,
        Deck::RakdosDelirium,
        Deck::AzoriusControl,
        Deck::IzzetProwess,
        Deck::EsperBlink,
    ];

    pub(crate) fn named(name: &str) -> Option<Self> {
        DECK_NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, deck)| *deck)
    }

    pub(crate) fn name(self) -> &'static str {
        DECK_NAMES
            .iter()
            .find(|(_, deck)| *deck == self)
            .map_or("", |(name, _)| name)
    }

    fn lists(self) -> (DeckList, DeckList) {
        match self {
            Deck::BorosEnergy => (&BOROS_MAIN, &BOROS_SIDEBOARD),
            Deck::EldraziTron => (&TRON_MAIN, &TRON_SIDEBOARD),
            Deck::PinnacleAffinity => (&AFFINITY_MAIN, &AFFINITY_SIDEBOARD),
            Deck::RakdosDelirium => (&RAKDOS_MAIN, &RAKDOS_SIDEBOARD),
            Deck::AzoriusControl => (&CONTROL_MAIN, &CONTROL_SIDEBOARD),
            Deck::IzzetProwess => (&PROWESS_MAIN, &PROWESS_SIDEBOARD),
            Deck::EsperBlink => (&BLINK_MAIN, &BLINK_SIDEBOARD),
            Deck::DimirControl => (&DIMIR_MAIN, &DIMIR_SIDEBOARD),
            Deck::RubyStorm => (&STORM_MAIN, &STORM_SIDEBOARD),
            Deck::AmuletTitan => (&AMULET_MAIN, &AMULET_SIDEBOARD),
            Deck::LivingEnd => (&LIVING_END_MAIN, &LIVING_END_SIDEBOARD),
            Deck::InstantReanimator => (&REANIMATOR_MAIN, &REANIMATOR_SIDEBOARD),
            Deck::DomainZoo => (&DOMAIN_MAIN, &DOMAIN_SIDEBOARD),
            Deck::ChordToolbox => (&TOOLBOX_MAIN, &TOOLBOX_SIDEBOARD),
            Deck::EsperControl => (&ESPER_MAIN, &ESPER_SIDEBOARD),
            Deck::BorosPonza => (&PONZA_MAIN, &PONZA_SIDEBOARD),
            Deck::AllosaurusCombo => (&ALLOSAURUS_MAIN, &ALLOSAURUS_SIDEBOARD),
            Deck::LandlessBelcher => (&BELCHER_MAIN, &BELCHER_SIDEBOARD),
            Deck::GruulValakut => (&VALAKUT_MAIN, &VALAKUT_SIDEBOARD),
            Deck::Burn => (&BURN_MAIN, &BURN_SIDEBOARD),
            Deck::GrixisReanimator => (&GRIXIS_MAIN, &GRIXIS_SIDEBOARD),
            Deck::EldraziAggro => (&ELDRAZI_MAIN, &ELDRAZI_SIDEBOARD),
        }
    }
}

/// The deck of each seat, in lobby join order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Matchup {
    pub(crate) first: Deck,
    pub(crate) second: Deck,
}

/// Every ordered pair of the decks in `DECK_NAMES`, mirrors included.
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

/// Every pair of decks from both seats, and every mirror.
pub(crate) const MATCHUPS: [Matchup; 36] = [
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
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::IzzetProwess,
    },
];

/// The matchups the Izzet Prowess deck added: each other deck from both
/// seats, and the mirror.
pub(crate) const PROWESS_MATCHUPS: [Matchup; 11] = [
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::IzzetProwess,
    },
];

/// The matchups the Esper Blink deck added: each other deck from both
/// seats, and the mirror.
pub(crate) const BLINK_MATCHUPS: [Matchup; 13] = [
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::EsperBlink,
    },
];

/// The matchups the Rakdos deck added.
pub(crate) const RAKDOS_MATCHUPS: [Matchup; 7] = [
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::RakdosDelirium,
    },
];

/// The matchups the Azorius Control deck added: each other deck from both
/// seats, and the mirror.
pub(crate) const CONTROL_MATCHUPS: [Matchup; 9] = [
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::AzoriusControl,
    },
];

/// The matchups the Dimir Control deck added: each other deck from both
/// seats, and the mirror.
pub(crate) const DIMIR_MATCHUPS: [Matchup; 15] = [
    Matchup {
        first: Deck::DimirControl,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::DimirControl,
    },
];

/// The matchups the Ruby Storm deck adds: each other deck from both seats,
/// and the mirror.
pub(crate) const STORM_MATCHUPS: [Matchup; 17] = [
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::RubyStorm,
    },
];

/// The matchups the Amulet Titan deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const AMULET_MATCHUPS: [Matchup; 19] = [
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::AmuletTitan,
    },
];

/// The matchups the Instant Reanimator deck adds: each other deck from
/// both seats, and the mirror.
pub(crate) const REANIMATOR_MATCHUPS: [Matchup; 23] = [
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::InstantReanimator,
    },
];

/// The matchups the Domain Zoo deck adds: each other deck from both seats,
/// and the mirror.
pub(crate) const DOMAIN_MATCHUPS: [Matchup; 25] = [
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::DomainZoo,
    },
];

/// The matchups the Chord Toolbox deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const TOOLBOX_MATCHUPS: [Matchup; 27] = [
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::ChordToolbox,
    },
];

/// The matchups the Esper Control deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const ESPER_MATCHUPS: [Matchup; 29] = [
    Matchup {
        first: Deck::EsperControl,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::EsperControl,
    },
];

/// The matchups the Boros Ponza deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const PONZA_MATCHUPS: [Matchup; 31] = [
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::BorosPonza,
    },
];

/// The matchups the Allosaurus Combo deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const ALLOSAURUS_MATCHUPS: [Matchup; 33] = [
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::AllosaurusCombo,
    },
];

/// The matchups the Landless Belcher deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const BELCHER_MATCHUPS: [Matchup; 35] = [
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::LandlessBelcher,
    },
];

/// The matchups the Gruul Valakut deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const VALAKUT_MATCHUPS: [Matchup; 37] = [
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::GruulValakut,
    },
];

/// The matchups the Burn deck adds: each other deck from both seats, and
/// the mirror.
pub(crate) const BURN_MATCHUPS: [Matchup; 39] = [
    Matchup {
        first: Deck::Burn,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::Burn,
    },
];

/// The matchups the Eldrazi Aggro deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const ELDRAZI_MATCHUPS: [Matchup; 43] = [
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::EldraziAggro,
    },
    Matchup {
        first: Deck::EldraziAggro,
        second: Deck::EldraziAggro,
    },
];

/// The matchups the Grixis Reanimator deck adds: each other deck from both
/// seats, and the mirror.
pub(crate) const GRIXIS_MATCHUPS: [Matchup; 41] = [
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::InstantReanimator,
    },
    Matchup {
        first: Deck::InstantReanimator,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::DomainZoo,
    },
    Matchup {
        first: Deck::DomainZoo,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::ChordToolbox,
    },
    Matchup {
        first: Deck::ChordToolbox,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::EsperControl,
    },
    Matchup {
        first: Deck::EsperControl,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::BorosPonza,
    },
    Matchup {
        first: Deck::BorosPonza,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::AllosaurusCombo,
    },
    Matchup {
        first: Deck::AllosaurusCombo,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::LandlessBelcher,
    },
    Matchup {
        first: Deck::LandlessBelcher,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::GruulValakut,
    },
    Matchup {
        first: Deck::GruulValakut,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::Burn,
    },
    Matchup {
        first: Deck::Burn,
        second: Deck::GrixisReanimator,
    },
    Matchup {
        first: Deck::GrixisReanimator,
        second: Deck::GrixisReanimator,
    },
];

/// The matchups the Living End deck adds: each other deck from both seats,
/// and the mirror.
pub(crate) const LIVING_END_MATCHUPS: [Matchup; 21] = [
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::BorosEnergy,
    },
    Matchup {
        first: Deck::BorosEnergy,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::EldraziTron,
    },
    Matchup {
        first: Deck::EldraziTron,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::PinnacleAffinity,
    },
    Matchup {
        first: Deck::PinnacleAffinity,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::RakdosDelirium,
    },
    Matchup {
        first: Deck::RakdosDelirium,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::AzoriusControl,
    },
    Matchup {
        first: Deck::AzoriusControl,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::IzzetProwess,
    },
    Matchup {
        first: Deck::IzzetProwess,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::EsperBlink,
    },
    Matchup {
        first: Deck::EsperBlink,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::DimirControl,
    },
    Matchup {
        first: Deck::DimirControl,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::RubyStorm,
    },
    Matchup {
        first: Deck::RubyStorm,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::AmuletTitan,
    },
    Matchup {
        first: Deck::AmuletTitan,
        second: Deck::LivingEnd,
    },
    Matchup {
        first: Deck::LivingEnd,
        second: Deck::LivingEnd,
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
        &AFFINITY_MAIN[..],
        &AFFINITY_SIDEBOARD[..],
        &RAKDOS_MAIN[..],
        &RAKDOS_SIDEBOARD[..],
        &CONTROL_MAIN[..],
        &CONTROL_SIDEBOARD[..],
        &PROWESS_MAIN[..],
        &PROWESS_SIDEBOARD[..],
        &BLINK_MAIN[..],
        &BLINK_SIDEBOARD[..],
        &DIMIR_MAIN[..],
        &DIMIR_SIDEBOARD[..],
        &STORM_MAIN[..],
        &STORM_SIDEBOARD[..],
        &AMULET_MAIN[..],
        &AMULET_SIDEBOARD[..],
        &LIVING_END_MAIN[..],
        &LIVING_END_SIDEBOARD[..],
        &REANIMATOR_MAIN[..],
        &REANIMATOR_SIDEBOARD[..],
        &DOMAIN_MAIN[..],
        &DOMAIN_SIDEBOARD[..],
        &TOOLBOX_MAIN[..],
        &TOOLBOX_SIDEBOARD[..],
        &ESPER_MAIN[..],
        &ESPER_SIDEBOARD[..],
        &PONZA_MAIN[..],
        &PONZA_SIDEBOARD[..],
        &ALLOSAURUS_MAIN[..],
        &ALLOSAURUS_SIDEBOARD[..],
        &BELCHER_MAIN[..],
        &BELCHER_SIDEBOARD[..],
        &VALAKUT_MAIN[..],
        &VALAKUT_SIDEBOARD[..],
        &BURN_MAIN[..],
        &BURN_SIDEBOARD[..],
        &GRIXIS_MAIN[..],
        &GRIXIS_SIDEBOARD[..],
        &ELDRAZI_MAIN[..],
        &ELDRAZI_SIDEBOARD[..],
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
