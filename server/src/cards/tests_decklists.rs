//! The preset decks the server tests play. The lists live in the frontend's
//! `presetDecks.json`, which the deck picker reads too, so both sides play the
//! same 75 cards. The source of each list is in that file.

use std::sync::LazyLock;

use serde::Deserialize;

use crate::deck::loader::DeckEntry;

const PRESET_DECKS_JSON: &str = include_str!("../../../frontend/src/utils/presetDecks.json");

/// A card name and its number of copies, in the order the list prints them.
pub(crate) type DeckList = &'static [(&'static str, u32)];

#[derive(Deserialize)]
pub(crate) struct PresetDeck {
    pub(crate) id: &'static str,
    pub(crate) main: Vec<(&'static str, u32)>,
    pub(crate) sideboard: Vec<(&'static str, u32)>,
}

pub(crate) static PRESET_DECKS: LazyLock<Vec<PresetDeck>> = LazyLock::new(|| {
    serde_json::from_str(PRESET_DECKS_JSON).expect("presetDecks.json is a list of preset decks")
});

fn preset(id: &str) -> &'static PresetDeck {
    PRESET_DECKS
        .iter()
        .find(|deck| deck.id == id)
        .unwrap_or_else(|| panic!("presetDecks.json has no deck {id}"))
}

macro_rules! preset_lists {
    ($main:ident, $sideboard:ident, $id:literal) => {
        pub(crate) static $main: LazyLock<DeckList> = LazyLock::new(|| &preset($id).main);
        pub(crate) static $sideboard: LazyLock<DeckList> = LazyLock::new(|| &preset($id).sideboard);
    };
}

preset_lists!(BOROS_MAIN, BOROS_SIDEBOARD, "boros-energy");
preset_lists!(TRON_MAIN, TRON_SIDEBOARD, "eldrazi-tron");
preset_lists!(AFFINITY_MAIN, AFFINITY_SIDEBOARD, "pinnacle-affinity");
preset_lists!(RAKDOS_MAIN, RAKDOS_SIDEBOARD, "rakdos-delirium");
preset_lists!(CONTROL_MAIN, CONTROL_SIDEBOARD, "azorius-control");
preset_lists!(PROWESS_MAIN, PROWESS_SIDEBOARD, "izzet-prowess");
preset_lists!(BLINK_MAIN, BLINK_SIDEBOARD, "esper-blink");
preset_lists!(DIMIR_MAIN, DIMIR_SIDEBOARD, "dimir-control");
preset_lists!(STORM_MAIN, STORM_SIDEBOARD, "ruby-storm");
preset_lists!(AMULET_MAIN, AMULET_SIDEBOARD, "amulet-titan");
preset_lists!(LIVING_END_MAIN, LIVING_END_SIDEBOARD, "living-end");
preset_lists!(REANIMATOR_MAIN, REANIMATOR_SIDEBOARD, "instant-reanimator");
preset_lists!(DOMAIN_MAIN, DOMAIN_SIDEBOARD, "domain-zoo");
preset_lists!(TOOLBOX_MAIN, TOOLBOX_SIDEBOARD, "chord-toolbox");
preset_lists!(ESPER_MAIN, ESPER_SIDEBOARD, "esper-control");
preset_lists!(PONZA_MAIN, PONZA_SIDEBOARD, "boros-ponza");
preset_lists!(ALLOSAURUS_MAIN, ALLOSAURUS_SIDEBOARD, "allosaurus-combo");
preset_lists!(BELCHER_MAIN, BELCHER_SIDEBOARD, "landless-belcher");
preset_lists!(VALAKUT_MAIN, VALAKUT_SIDEBOARD, "gruul-valakut");
preset_lists!(BURN_MAIN, BURN_SIDEBOARD, "burn");
preset_lists!(GRIXIS_MAIN, GRIXIS_SIDEBOARD, "grixis-reanimator");
preset_lists!(ELDRAZI_MAIN, ELDRAZI_SIDEBOARD, "eldrazi-aggro");
preset_lists!(GORYOS_MAIN, GORYOS_SIDEBOARD, "esper-goryos");

pub(crate) fn entries(deck: &[(&str, u32)]) -> Vec<DeckEntry> {
    deck.iter()
        .map(|(name, count)| DeckEntry {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}
