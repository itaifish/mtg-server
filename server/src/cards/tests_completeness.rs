use std::collections::HashSet;

use super::registry::{all_cards, CARD_SETS};
use super::{all_card_names, card_by_name, card_by_oracle_id};

const REGISTERED_CARDS: [&str; 112] = [
    "Ajani's Pridemate",
    "Ajani, Nacatl Pariah",
    "All Is Dust",
    "Arcbound Ravager",
    "Arena of Glory",
    "Arid Mesa",
    "Blood Moon",
    "Bloodstained Mire",
    "Captain James T. Kirk",
    "Celestial Purge",
    "Centaur Courser",
    "Chalice of the Void",
    "Claws of Gix",
    "Consign to Memory",
    "Coral Merfolk",
    "Craw Wurm",
    "Damping Sphere",
    "Devourer of Destiny",
    "Dismember",
    "Disruptor Flute",
    "Divination",
    "Eldrazi Temple",
    "Elegant Parlor",
    "Elvish Mystic",
    "Emry, Lurker of the Loch",
    "Engineered Explosives",
    "Ensnaring Bridge",
    "Expedition Map",
    "Extinguisher Battleship",
    "Fiery Islet",
    "Flooded Strand",
    "Forest",
    "Galvanic Blast",
    "Galvanic Discharge",
    "Glaring Fleshraker",
    "Goblin Bombardment",
    "Goblin Piker",
    "Grafdigger's Cage",
    "Gray Ogre",
    "Grizzly Bears",
    "Guide of Souls",
    "Healing Salve",
    "High Noon",
    "Hill Giant",
    "Island",
    "Kappa Cannoneer",
    "Karn, the Great Creator",
    "Kozilek's Command",
    "Krang, Master Mind",
    "Lightning Bolt",
    "Liquimetal Coating",
    "Llanowar Elves",
    "Marsh Flats",
    "Metallic Rebuke",
    "Mind Rot",
    "Mind Stone",
    "Mishra's Bauble",
    "Mountain",
    "Mox Opal",
    "Obsidian Charmaw",
    "Ocelot Pride",
    "Orim's Chant",
    "Pinnacle Emissary",
    "Pithing Needle",
    "Plains",
    "Polluted Delta",
    "Prismatic Ending",
    "Ragavan, Nimble Pilferer",
    "Rest in Peace",
    "Runeclaw Bear",
    "Sacred Foundry",
    "Salvage Titan",
    "Sanctifier en-Vec",
    "Savannah Lions",
    "Seasoned Pyromancer",
    "Shadowspear",
    "Shattering Spree",
    "Shivan Reef",
    "Siege Mastodon",
    "Sink into Stupor",
    "Skateboard",
    "Soul Warden",
    "Spirebluff Canal",
    "Steam Vents",
    "Sundering Titan",
    "Swamp",
    "The Filigree Sylex",
    "The Stone Brain",
    "Thought-Knot Seer",
    "Thraben Charm",
    "Tormod's Crypt",
    "Torpor Orb",
    "Trinisphere",
    "Ugin's Labyrinth",
    "Ugin, Eye of the Storms",
    "Ulamog, the Ceaseless Hunger",
    "Urza's Mine",
    "Urza's Power Plant",
    "Urza's Saga",
    "Urza's Tower",
    "Vexing Bauble",
    "Voice of Victory",
    "Walking Ballista",
    "Walking Corpse",
    "Wastes",
    "Weapons Manufacturing",
    "Wear // Tear",
    "Welding Jar",
    "Whipflare",
    "Windswept Heath",
    "Wooded Foothills",
    "Wrath of the Skies",
];

#[test]
fn registry_holds_exactly_the_expected_cards() {
    let mut names = all_card_names();
    names.sort_unstable();
    assert_eq!(names, REGISTERED_CARDS);
}

#[test]
fn every_expected_card_resolves_by_name_and_by_oracle_id() {
    for name in REGISTERED_CARDS {
        let by_name = card_by_name(name).unwrap_or_else(|| panic!("'{name}' is not registered"));
        assert_eq!(by_name.name, name);

        let by_oracle_id = card_by_oracle_id(&by_name.oracle_id)
            .unwrap_or_else(|| panic!("'{name}' does not resolve by oracle id"));
        assert_eq!(by_oracle_id.name, name);
    }
}

#[test]
fn no_card_set_is_empty() {
    for cards in CARD_SETS {
        assert!(!cards().is_empty());
    }
}

#[test]
fn every_card_in_every_set_is_registered() {
    for card in all_cards() {
        assert!(
            card_by_name(&card.name).is_some(),
            "'{}' is not registered",
            card.name
        );
    }
}

#[test]
fn card_names_are_unique_across_sets() {
    let cards = all_cards();
    let names: HashSet<&str> = cards.iter().map(|card| card.name.as_str()).collect();
    assert_eq!(names.len(), cards.len());
}

#[test]
fn oracle_ids_are_present_and_unique_across_sets() {
    let cards = all_cards();
    let oracle_ids: HashSet<&str> = cards.iter().map(|card| card.oracle_id.as_str()).collect();
    assert!(!oracle_ids.contains(""));
    assert_eq!(oracle_ids.len(), cards.len());
}

#[test]
fn unknown_card_does_not_resolve() {
    assert!(card_by_name("Black Lotus").is_none());
    assert!(card_by_oracle_id("not-an-oracle-id").is_none());
}
