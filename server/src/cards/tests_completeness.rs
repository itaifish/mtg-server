use std::collections::HashSet;

use super::registry::{all_cards, CARD_SETS};
use super::{all_card_names, card_by_name, card_by_oracle_id};

const REGISTERED_CARDS: [&str; 252] = [
    "Ajani's Pridemate",
    "Ajani, Nacatl Pariah",
    "All Is Dust",
    "Amulet of Vigor",
    "Arboreal Grazer",
    "Arcbound Ravager",
    "Arena of Glory",
    "Arid Mesa",
    "Artist's Talent",
    "Ba Sing Se",
    "Blood Crypt",
    "Blood Moon",
    "Bloodstained Mire",
    "Boggart Trawler",
    "Boil",
    "Boseiju, Who Endures",
    "Breeding Pool",
    "Brotherhood's End",
    "Captain James T. Kirk",
    "Celestial Colonnade",
    "Celestial Purge",
    "Centaur Courser",
    "Chalice of the Void",
    "Choke",
    "Clarion Conqueror",
    "Claws of Gix",
    "Cling to Dust",
    "Colossal Skyturtle",
    "Commercial District",
    "Consign to Memory",
    "Coral Merfolk",
    "Cori-Steel Cutter",
    "Counterspell",
    "Craw Wurm",
    "Crumbling Vestige",
    "Cultivator Colossus",
    "Damping Sphere",
    "Dark Matter Manipulator",
    "Day's Undoing",
    "Desperate Ritual",
    "Detective's Phoenix",
    "Devourer of Destiny",
    "Dismember",
    "Disruptor Flute",
    "Divination",
    "Dragon's Rage Channeler",
    "Drown in the Loch",
    "Dryad Arbor",
    "Echoing Deeps",
    "Eldrazi Temple",
    "Elegant Parlor",
    "Elvish Mystic",
    "Emperor of Bones",
    "Empty the Warrens",
    "Emry, Lurker of the Loch",
    "End of the Hunt",
    "Endurance",
    "Engineered Explosives",
    "Ensnaring Bridge",
    "Ephemerate",
    "Erode",
    "Expedition Map",
    "Expressive Iteration",
    "Extinguisher Battleship",
    "Fatal Push",
    "Fear of Missing Out",
    "Fiery Islet",
    "Firespout",
    "Flickerwisp",
    "Flooded Strand",
    "Force of Negation",
    "Force of Vigor",
    "Forest",
    "Galvanic Blast",
    "Galvanic Discharge",
    "Geier Reach Sanitarium",
    "Generous Ent",
    "Genesis Device",
    "Glaring Fleshraker",
    "Glistening Deluge",
    "Goblin Bombardment",
    "Goblin Piker",
    "Godless Shrine",
    "Grafdigger's Cage",
    "Grapeshot",
    "Gray Ogre",
    "Green Sun's Zenith",
    "Grizzly Bears",
    "Gruul Turf",
    "Guide of Souls",
    "Hallowed Fountain",
    "Hanweir Battlements",
    "Harbinger of the Seas",
    "Healing Salve",
    "Hedge Maze",
    "Hex Magic",
    "High Noon",
    "Hill Giant",
    "Inevitable Betrayal",
    "Into the Flood Maw",
    "Island",
    "Isochron Scepter",
    "Kaito, Bane of Nightmares",
    "Kappa Cannoneer",
    "Karn, the Great Creator",
    "Kozilek's Command",
    "Krang, Master Mind",
    "Lava Dart",
    "Leyline of the Void",
    "Lightning Bolt",
    "Liliana of the Veil",
    "Liquimetal Coating",
    "Living End",
    "Llanowar Elves",
    "Manamorphose",
    "Marsh Flats",
    "Meltdown",
    "Metallic Rebuke",
    "Meticulous Archive",
    "Mind Rot",
    "Mind Stone",
    "Mirrorpool",
    "Mishra's Bauble",
    "Misty Rainforest",
    "Monastery Swiftspear",
    "Monumental Henge",
    "Moonshadow",
    "Mountain",
    "Mox Opal",
    "Murktide Regent",
    "Mutagenic Growth",
    "Mystical Dispute",
    "Narset, Parter of Veils",
    "Nethergoyf",
    "Nihil Spellbomb",
    "Ob Nixilis, the Adversary",
    "Obsidian Charmaw",
    "Ocelot Pride",
    "Oliphaunt",
    "Orcish Bowmasters",
    "Orim's Chant",
    "Otawara, Soaring City",
    "Overlord of the Balemurk",
    "Past in Flames",
    "Pest Control",
    "Phelia, Exuberant Shepherd",
    "Pinnacle Emissary",
    "Pithing Needle",
    "Plains",
    "Polluted Delta",
    "Preordain",
    "Primeval Titan",
    "Prismatic Ending",
    "Psychic Frog",
    "Pyretic Ritual",
    "Quantum Riddler",
    "Ragavan, Nimble Pilferer",
    "Ral, Monsoon Mage",
    "Raucous Theater",
    "Razorgrass Ambush",
    "Reckless Impulse",
    "Relic of Progenitus",
    "Rest in Peace",
    "Roiling Canopy",
    "Ruby Medallion",
    "Runeclaw Bear",
    "Sacred Foundry",
    "Sakura-Tribe Scout",
    "Salvage Titan",
    "Sanctifier en-Vec",
    "Sanctum Prelate",
    "Savannah Lions",
    "Scalding Tarn",
    "Scapeshift",
    "Seasoned Cryomancer",
    "Seasoned Pyromancer",
    "Shadowspear",
    "Shadowy Backstreet",
    "Shardless Agent",
    "Shattering Spree",
    "Shivan Reef",
    "Siege Mastodon",
    "Silence",
    "Simic Growth Chamber",
    "Sink into Stupor",
    "Skateboard",
    "Skyline Cascade",
    "Slickshot Show-Off",
    "Solitude",
    "Soul Warden",
    "Spell Pierce",
    "Spell Snare",
    "Spelunking",
    "Spirebluff Canal",
    "Steam Vents",
    "Stomping Ground",
    "Street Wraith",
    "Striped Riverwinder",
    "Subtlety",
    "Summoner's Pact",
    "Sundering Titan",
    "Supreme Verdict",
    "Swamp",
    "Tamiyo, Inquisitive Student",
    "Teferi, Time Raveler",
    "Temple Garden",
    "The Filigree Sylex",
    "The Stone Brain",
    "Theorist's Sanctum",
    "Thought-Knot Seer",
    "Thoughtseize",
    "Thraben Charm",
    "Thundering Falls",
    "Tolaria West",
    "Tormod's Crypt",
    "Torpor Orb",
    "Toxic Deluge",
    "Trinisphere",
    "Troll of Khazad-dûm",
    "Twinned Vision",
    "Ugin's Labyrinth",
    "Ugin, Eye of the Storms",
    "Ulamog, the Ceaseless Hunger",
    "Undercity Sewers",
    "Unholy Heat",
    "Urza's Mine",
    "Urza's Power Plant",
    "Urza's Saga",
    "Urza's Tower",
    "Valakut Awakening",
    "Vesuva",
    "Vexing Bauble",
    "Violent Outburst",
    "Violent Urge",
    "Voice of Victory",
    "Waker of Waves",
    "Walking Ballista",
    "Walking Corpse",
    "Wastes",
    "Watery Grave",
    "Weapons Manufacturing",
    "Wear // Tear",
    "Welding Jar",
    "Whipflare",
    "Windswept Heath",
    "Wish",
    "Wistfulness",
    "Witch Enchanter",
    "Wooded Foothills",
    "Wrath of the Skies",
    "Wrenn's Resolve",
    "Yavimaya, Cradle of Growth",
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
