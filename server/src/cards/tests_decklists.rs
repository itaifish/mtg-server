use crate::deck::loader::DeckEntry;

pub(crate) const BOROS_MAIN: [(&str, u32); 20] = [
    ("Ajani, Nacatl Pariah", 4),
    ("Arena of Glory", 3),
    ("Elegant Parlor", 2),
    ("Blood Moon", 1),
    ("Captain James T. Kirk", 3),
    ("Flooded Strand", 3),
    ("Galvanic Discharge", 4),
    ("Goblin Bombardment", 3),
    ("Guide of Souls", 4),
    ("Lightning Bolt", 2),
    ("Marsh Flats", 4),
    ("Ragavan, Nimble Pilferer", 4),
    ("Ocelot Pride", 4),
    ("Sacred Foundry", 3),
    ("Plains", 3),
    ("Seasoned Pyromancer", 3),
    ("Thraben Charm", 1),
    ("Voice of Victory", 4),
    ("Mountain", 1),
    ("Arid Mesa", 4),
];

pub(crate) const BOROS_SIDEBOARD: [(&str, u32); 10] = [
    ("Blood Moon", 2),
    ("Sanctifier en-Vec", 2),
    ("Celestial Purge", 1),
    ("High Noon", 2),
    ("Obsidian Charmaw", 2),
    ("Prismatic Ending", 1),
    ("Rest in Peace", 1),
    ("Wrath of the Skies", 2),
    ("Wear // Tear", 1),
    ("Orim's Chant", 1),
];

pub(crate) const TRON_MAIN: [(&str, u32); 20] = [
    ("All Is Dust", 1),
    ("Chalice of the Void", 1),
    ("Trinisphere", 1),
    ("Dismember", 2),
    ("Expedition Map", 4),
    ("Ugin, Eye of the Storms", 4),
    ("Karn, the Great Creator", 4),
    ("Kozilek's Command", 4),
    ("Mind Stone", 4),
    ("Ulamog, the Ceaseless Hunger", 2),
    ("Glaring Fleshraker", 3),
    ("Devourer of Destiny", 4),
    ("Thought-Knot Seer", 4),
    ("Swamp", 1),
    ("Wastes", 1),
    ("Ugin's Labyrinth", 4),
    ("Urza's Mine", 4),
    ("Urza's Power Plant", 4),
    ("Eldrazi Temple", 4),
    ("Urza's Tower", 4),
];

pub(crate) const TRON_SIDEBOARD: [(&str, u32); 12] = [
    ("Walking Ballista", 1),
    ("Disruptor Flute", 4),
    ("The Filigree Sylex", 1),
    ("Extinguisher Battleship", 1),
    ("Grafdigger's Cage", 1),
    ("Sundering Titan", 1),
    ("Liquimetal Coating", 1),
    ("Ensnaring Bridge", 1),
    ("The Stone Brain", 1),
    ("Tormod's Crypt", 1),
    ("Torpor Orb", 1),
    ("Trinisphere", 1),
];

/// Pinnacle Affinity, mtgtop8 deck 923679.
pub(crate) const AFFINITY_MAIN: [(&str, u32); 23] = [
    ("Arcbound Ravager", 1),
    ("Emry, Lurker of the Loch", 2),
    ("Pinnacle Emissary", 4),
    ("Kappa Cannoneer", 4),
    ("Salvage Titan", 2),
    ("Krang, Master Mind", 1),
    ("Mishra's Bauble", 4),
    ("Tormod's Crypt", 4),
    ("Engineered Explosives", 4),
    ("Claws of Gix", 4),
    ("Welding Jar", 1),
    ("Mox Opal", 4),
    ("Pithing Needle", 1),
    ("Shadowspear", 1),
    ("Skateboard", 1),
    ("Sink into Stupor", 1),
    ("Urza's Saga", 4),
    ("Weapons Manufacturing", 4),
    ("Steam Vents", 2),
    ("Spirebluff Canal", 4),
    ("Island", 3),
    ("Fiery Islet", 2),
    ("Shivan Reef", 2),
];

pub(crate) const AFFINITY_SIDEBOARD: [(&str, u32); 8] = [
    ("Vexing Bauble", 1),
    ("Consign to Memory", 3),
    ("Galvanic Blast", 2),
    ("Shattering Spree", 1),
    ("Damping Sphere", 2),
    ("Whipflare", 2),
    ("Blood Moon", 1),
    ("Metallic Rebuke", 3),
];

pub(crate) fn entries(deck: &[(&str, u32)]) -> Vec<DeckEntry> {
    deck.iter()
        .map(|(name, count)| DeckEntry {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}

/// Rakdos Delirium, mtgtop8 deck 923565.
pub(crate) const RAKDOS_MAIN: [(&str, u32); 21] = [
    ("Street Wraith", 4),
    ("Troll of Khazad-dûm", 1),
    ("Nethergoyf", 4),
    ("Detective's Phoenix", 4),
    ("Fear of Missing Out", 4),
    ("Moonshadow", 4),
    ("Dark Matter Manipulator", 4),
    ("Mishra's Bauble", 4),
    ("Nihil Spellbomb", 1),
    ("Fatal Push", 2),
    ("Lightning Bolt", 4),
    ("Thoughtseize", 4),
    ("Kaito, Bane of Nightmares", 2),
    ("Swamp", 2),
    ("Blood Crypt", 3),
    ("Watery Grave", 1),
    ("Bloodstained Mire", 4),
    ("Polluted Delta", 4),
    ("Marsh Flats", 2),
    ("Raucous Theater", 1),
    ("Undercity Sewers", 1),
];

pub(crate) const RAKDOS_SIDEBOARD: [(&str, u32); 9] = [
    ("Fatal Push", 2),
    ("Liliana of the Veil", 1),
    ("Ob Nixilis, the Adversary", 1),
    ("Glistening Deluge", 2),
    ("Consign to Memory", 3),
    ("Vexing Bauble", 1),
    ("End of the Hunt", 1),
    ("Leyline of the Void", 3),
    ("Meltdown", 1),
];

/// Azorius Control (Scepter Chant), mtgtop8 deck 923678: _BigMom_, 3-4 at
/// MTGO Challenge 32 on 12/12/26. The main deck is also the one nahuel10
/// placed 5-8 with on 13/12/26 (deck 923572).
pub(crate) const CONTROL_MAIN: [(&str, u32); 26] = [
    ("Preordain", 2),
    ("Polluted Delta", 2),
    ("Day's Undoing", 4),
    ("Otawara, Soaring City", 1),
    ("Geier Reach Sanitarium", 1),
    ("Orim's Chant", 4),
    ("Monumental Henge", 1),
    ("Meticulous Archive", 2),
    ("Isochron Scepter", 1),
    ("Plains", 2),
    ("Narset, Parter of Veils", 4),
    ("Hallowed Fountain", 2),
    ("Godless Shrine", 1),
    ("Flooded Strand", 4),
    ("Erode", 2),
    ("Prismatic Ending", 3),
    ("Razorgrass Ambush", 1),
    ("Celestial Colonnade", 1),
    ("Sink into Stupor", 1),
    ("Solitude", 4),
    ("Teferi, Time Raveler", 4),
    ("Thundering Falls", 1),
    ("Arid Mesa", 3),
    ("Silence", 4),
    ("Wrath of the Skies", 3),
    ("Island", 2),
];

/// Izzet Prowess (mtgtop8 "UR Aggro", list "UR Cutter Prowess"), mtgtop8
/// deck 922813: Danielpena397, 5-8 at MTGO Challenge 32 on 11/12/26.
pub(crate) const PROWESS_MAIN: [(&str, u32); 18] = [
    ("Scalding Tarn", 3),
    ("Preordain", 4),
    ("Cori-Steel Cutter", 4),
    ("Dragon's Rage Channeler", 4),
    ("Expressive Iteration", 3),
    ("Fiery Islet", 2),
    ("Mutagenic Growth", 4),
    ("Mountain", 3),
    ("Monastery Swiftspear", 4),
    ("Mishra's Bauble", 4),
    ("Slickshot Show-Off", 4),
    ("Bloodstained Mire", 3),
    ("Lightning Bolt", 4),
    ("Arid Mesa", 3),
    ("Violent Urge", 3),
    ("Steam Vents", 3),
    ("Thundering Falls", 1),
    ("Lava Dart", 4),
];

pub(crate) const PROWESS_SIDEBOARD: [(&str, u32); 7] = [
    ("Consign to Memory", 3),
    ("Into the Flood Maw", 2),
    ("Tormod's Crypt", 2),
    ("Mystical Dispute", 1),
    ("Spell Pierce", 2),
    ("Meltdown", 1),
    ("Unholy Heat", 4),
];

/// Esper Blink (mtgtop8 deck 922814): RespectTheCat, 1st at MTGO Challenge
/// 32 on 11/12/26 (60 main, 15 sideboard).
pub(crate) const BLINK_MAIN: [(&str, u32); 24] = [
    ("Solitude", 4),
    ("Overlord of the Balemurk", 4),
    ("Ephemerate", 2),
    ("Marsh Flats", 4),
    ("Flooded Strand", 4),
    ("Flickerwisp", 3),
    ("Shadowy Backstreet", 1),
    ("Fatal Push", 4),
    ("Plains", 2),
    ("Thoughtseize", 4),
    ("Meticulous Archive", 1),
    ("Watery Grave", 1),
    ("Witch Enchanter", 4),
    ("Teferi, Time Raveler", 2),
    ("Swamp", 1),
    ("Boggart Trawler", 1),
    ("Hallowed Fountain", 1),
    ("Polluted Delta", 1),
    ("Undercity Sewers", 1),
    ("Godless Shrine", 2),
    ("Emperor of Bones", 3),
    ("Phelia, Exuberant Shepherd", 4),
    ("Quantum Riddler", 4),
    ("Pest Control", 2),
];

pub(crate) const BLINK_SIDEBOARD: [(&str, u32); 6] = [
    ("Teferi, Time Raveler", 1),
    ("Consign to Memory", 4),
    ("Wrath of the Skies", 3),
    ("High Noon", 3),
    ("Sanctifier en-Vec", 2),
    ("Damping Sphere", 2),
];

/// Ruby Storm, mtgtop8 deck 924454: 5-8 at MTGO Challenge 32 on 14/12/26.
pub(crate) const STORM_MAIN: [(&str, u32); 22] = [
    ("Scalding Tarn", 2),
    ("Artist's Talent", 1),
    ("Blood Crypt", 1),
    ("Ruby Medallion", 4),
    ("Elegant Parlor", 1),
    ("Ral, Monsoon Mage", 4),
    ("Hex Magic", 4),
    ("Past in Flames", 3),
    ("Raucous Theater", 1),
    ("Pyretic Ritual", 4),
    ("Manamorphose", 4),
    ("Reckless Impulse", 4),
    ("Desperate Ritual", 4),
    ("Bloodstained Mire", 3),
    ("Sacred Foundry", 1),
    ("Twinned Vision", 2),
    ("Valakut Awakening", 2),
    ("Wish", 2),
    ("Arid Mesa", 3),
    ("Wrenn's Resolve", 4),
    ("Wooded Foothills", 3),
    ("Mountain", 3),
];

pub(crate) const STORM_SIDEBOARD: [(&str, u32); 7] = [
    ("Past in Flames", 1),
    ("Grapeshot", 1),
    ("Empty the Warrens", 1),
    ("Prismatic Ending", 4),
    ("Wear // Tear", 3),
    ("Thoughtseize", 4),
    ("Brotherhood's End", 1),
];

/// Dimir Control, mtgtop8 deck 924234: Daniele Fabiani, 3-4 at Winter
/// Edition @ Gartèn San Severino Marche on 13/12/26.
pub(crate) const DIMIR_MAIN: [(&str, u32); 27] = [
    ("Preordain", 1),
    ("Drown in the Loch", 1),
    ("Kaito, Bane of Nightmares", 1),
    ("Cling to Dust", 1),
    ("Sink into Stupor", 2),
    ("Spell Snare", 2),
    ("Counterspell", 3),
    ("Force of Negation", 4),
    ("Fatal Push", 4),
    ("Thoughtseize", 4),
    ("Harbinger of the Seas", 1),
    ("Murktide Regent", 1),
    ("Orcish Bowmasters", 2),
    ("Tamiyo, Inquisitive Student", 2),
    ("Subtlety", 3),
    ("Quantum Riddler", 4),
    ("Psychic Frog", 4),
    ("Otawara, Soaring City", 1),
    ("Marsh Flats", 1),
    ("Flooded Strand", 1),
    ("Swamp", 1),
    ("Theorist's Sanctum", 1),
    ("Undercity Sewers", 2),
    ("Island", 2),
    ("Bloodstained Mire", 3),
    ("Polluted Delta", 4),
    ("Watery Grave", 4),
];

pub(crate) const DIMIR_SIDEBOARD: [(&str, u32); 6] = [
    ("Toxic Deluge", 1),
    ("Mystical Dispute", 3),
    ("Leyline of the Void", 4),
    ("Engineered Explosives", 1),
    ("Consign to Memory", 4),
    ("Harbinger of the Seas", 2),
];

pub(crate) const CONTROL_SIDEBOARD: [(&str, u32); 5] = [
    ("Consign to Memory", 4),
    ("Mystical Dispute", 3),
    ("Sanctifier en-Vec", 3),
    ("Sanctum Prelate", 3),
    ("Supreme Verdict", 2),
];

/// Amulet Titan, mtgtop8 deck 924449: kanister, 2nd at MTGO Challenge 32 on
/// 14/12/26 (https://www.mtgtop8.com/event?e=95496&d=924449&f=MO).
pub(crate) const AMULET_MAIN: [(&str, u32); 25] = [
    ("Arboreal Grazer", 4),
    ("Tolaria West", 1),
    ("Scapeshift", 3),
    ("Summoner's Pact", 1),
    ("Crumbling Vestige", 4),
    ("Simic Growth Chamber", 4),
    ("Echoing Deeps", 1),
    ("Primeval Titan", 4),
    ("Hanweir Battlements", 1),
    ("Mirrorpool", 1),
    ("Gruul Turf", 4),
    ("Green Sun's Zenith", 4),
    ("Forest", 3),
    ("Spelunking", 4),
    ("Cultivator Colossus", 1),
    ("Urza's Saga", 4),
    ("Amulet of Vigor", 4),
    ("Boseiju, Who Endures", 3),
    ("Otawara, Soaring City", 1),
    ("Dryad Arbor", 1),
    ("Vesuva", 1),
    ("Yavimaya, Cradle of Growth", 1),
    ("Roiling Canopy", 1),
    ("Genesis Device", 3),
    ("Sakura-Tribe Scout", 1),
];

pub(crate) const AMULET_SIDEBOARD: [(&str, u32); 9] = [
    ("Skyline Cascade", 1),
    ("Dismember", 3),
    ("Trinisphere", 2),
    ("Ba Sing Se", 1),
    ("Relic of Progenitus", 2),
    ("Force of Vigor", 2),
    ("Choke", 1),
    ("Boil", 1),
    ("Firespout", 2),
];

/// Living End, mtgtop8 deck 924330: fradev1988, 2nd at MTGO Challenge 16 on
/// 15/12/26 (https://www.mtgtop8.com/event?e=95481&d=924330&f=MO).
pub(crate) const LIVING_END_MAIN: [(&str, u32); 27] = [
    ("Thundering Falls", 1),
    ("Colossal Skyturtle", 1),
    ("Temple Garden", 1),
    ("Endurance", 4),
    ("Street Wraith", 4),
    ("Stomping Ground", 1),
    ("Generous Ent", 3),
    ("Hedge Maze", 1),
    ("Steam Vents", 1),
    ("Shardless Agent", 4),
    ("Sacred Foundry", 1),
    ("Oliphaunt", 4),
    ("Misty Rainforest", 4),
    ("Seasoned Cryomancer", 2),
    ("Living End", 3),
    ("Sink into Stupor", 1),
    ("Island", 1),
    ("Forest", 1),
    ("Force of Negation", 4),
    ("Striped Riverwinder", 2),
    ("Subtlety", 4),
    ("Commercial District", 1),
    ("Breeding Pool", 1),
    ("Valakut Awakening", 1),
    ("Violent Outburst", 4),
    ("Waker of Waves", 1),
    ("Wistfulness", 4),
];

pub(crate) const LIVING_END_SIDEBOARD: [(&str, u32); 6] = [
    ("Brotherhood's End", 1),
    ("Clarion Conqueror", 3),
    ("Force of Vigor", 3),
    ("Inevitable Betrayal", 2),
    ("Mystical Dispute", 4),
    ("Teferi, Time Raveler", 2),
];

/// Instant Reanimator, mtgtop8 deck 924447: Rvng, 1st at MTGO Challenge 32
/// on 14/12/26 (https://www.mtgtop8.com/event?e=95496&d=924447&f=MO).
pub(crate) const REANIMATOR_MAIN: [(&str, u32); 28] = [
    ("Ephemerate", 4),
    ("Faithful Mending", 2),
    ("Fallaji Archaeologist", 3),
    ("Polluted Delta", 4),
    ("Hallowed Fountain", 1),
    ("Meticulous Archive", 1),
    ("Marsh Flats", 4),
    ("Island", 1),
    ("Griselbrand", 2),
    ("Watery Grave", 1),
    ("Plains", 1),
    ("Goryo's Vengeance", 4),
    ("Prismatic Ending", 2),
    ("Shadowy Backstreet", 1),
    ("Overgrown Tomb", 1),
    ("Swamp", 1),
    ("Flooded Strand", 3),
    ("Undercity Sewers", 1),
    ("Godless Shrine", 1),
    ("Thoughtseize", 4),
    ("Solitude", 4),
    ("March of Otherworldly Light", 1),
    ("Atraxa, Grand Unifier", 4),
    ("Quantum Riddler", 1),
    ("Force of Negation", 2),
    ("Psychic Frog", 4),
    ("Otherworldly Gaze", 1),
    ("Superior Spider-Man", 1),
];

pub(crate) const REANIMATOR_SIDEBOARD: [(&str, u32); 8] = [
    ("Quantum Riddler", 2),
    ("Consign to Memory", 3),
    ("Mystical Dispute", 3),
    ("Wrath of the Skies", 3),
    ("Teferi, Time Raveler", 1),
    ("Celestial Purge", 1),
    ("Spell Snare", 1),
    ("The Theorist, Jace Beleren", 1),
];

/// Domain Zoo (4/5c Aggro), mtgtop8 deck 921894: Pleyboy, 2nd at MTGO
/// Challenge 32 on 07/12/26
/// (https://www.mtgtop8.com/event?e=95125&d=921894&f=MO).
pub(crate) const DOMAIN_MAIN: [(&str, u32); 24] = [
    ("Phelia, Exuberant Shepherd", 3),
    ("Territorial Kavu", 4),
    ("Scion of Draco", 4),
    ("Lightning Bolt", 4),
    ("Arena of Glory", 2),
    ("Flooded Strand", 4),
    ("Mountain", 1),
    ("Plains", 1),
    ("Temple Garden", 1),
    ("Wooded Foothills", 4),
    ("Steam Vents", 2),
    ("Thundering Falls", 1),
    ("Arid Mesa", 4),
    ("Indatha Triome", 1),
    ("Leyline Binding", 4),
    ("Consign to Memory", 1),
    ("Quantum Riddler", 4),
    ("Blood Crypt", 1),
    ("Leyline of the Guildpact", 4),
    ("Lush Portico", 1),
    ("Pest Control", 1),
    ("Stubborn Denial", 3),
    ("Ragavan, Nimble Pilferer", 4),
    ("Teferi, Time Raveler", 1),
];

pub(crate) const DOMAIN_SIDEBOARD: [(&str, u32); 8] = [
    ("Consign to Memory", 3),
    ("Teferi, Time Raveler", 1),
    ("Mystical Dispute", 3),
    ("Wear // Tear", 2),
    ("Obsidian Charmaw", 2),
    ("Wrath of the Skies", 2),
    ("Rest in Peace", 1),
    ("Brotherhood's End", 1),
];

/// Chord Toolbox (Creatures Toolbox), mtgtop8 deck 923567: Erleb666, 3-4 at
/// Sunday Night - Aledark99 on 13/12/26
/// (https://www.mtgtop8.com/event?e=95372&d=923567&f=MO).
pub(crate) const TOOLBOX_MAIN: [(&str, u32); 25] = [
    ("Ajani, Nacatl Pariah", 4),
    ("Carrion Feeder", 3),
    ("Cauldron Familiar", 4),
    ("Delighted Halfling", 2),
    ("Endurance", 1),
    ("Gilded Goose", 4),
    ("Haywire Mite", 1),
    ("Samwise Gamgee", 4),
    ("Yawgmoth, Thran Physician", 1),
    ("Young Wolf", 3),
    ("Chord of Calling", 4),
    ("Birthing Ritual", 4),
    ("Goblin Bombardment", 3),
    ("Boseiju, Who Endures", 2),
    ("City of Brass", 3),
    ("Dryad Arbor", 1),
    ("Forest", 1),
    ("Godless Shrine", 1),
    ("Lush Portico", 1),
    ("Overgrown Tomb", 2),
    ("Stomping Ground", 1),
    ("Temple Garden", 1),
    ("Verdant Catacombs", 4),
    ("Windswept Heath", 4),
    ("Wooded Foothills", 1),
];

pub(crate) const TOOLBOX_SIDEBOARD: [(&str, u32); 13] = [
    ("Endurance", 1),
    ("Abrupt Decay", 1),
    ("Boromir, Warden of the Tower", 1),
    ("Dewdrop Cure", 1),
    ("Fatal Push", 1),
    ("Force of Vigor", 2),
    ("Gaddock Teeg", 1),
    ("Grist, the Hunger Tide", 1),
    ("Prismatic Ending", 1),
    ("Sanctifier en-Vec", 1),
    ("Skyclave Apparition", 1),
    ("Thoughtseize", 2),
    ("Vexing Bauble", 1),
];

/// Esper Control, mtgtop8 deck 922340: sokos13, 3-4 at MTGO Challenge 32 on
/// 10/12/26 (https://www.mtgtop8.com/event?e=95199&d=922340&f=MO).
pub(crate) const ESPER_MAIN: [(&str, u32); 27] = [
    ("Teferi, Time Raveler", 1),
    ("Cling to Dust", 1),
    ("Spell Snare", 1),
    ("Strix Serenade", 1),
    ("Consign to Memory", 2),
    ("Ephemerate", 2),
    ("No More Lies", 3),
    ("Prismatic Ending", 4),
    ("Thoughtseize", 4),
    ("Ketramose, the New Dawn", 2),
    ("Solitude", 4),
    ("Quantum Riddler", 4),
    ("Psychic Frog", 4),
    ("Phelia, Exuberant Shepherd", 4),
    ("Godless Shrine", 1),
    ("Meticulous Archive", 1),
    ("River of Tears", 1),
    ("Watery Grave", 1),
    ("Undercity Sewers", 1),
    ("Swamp", 1),
    ("Plains", 1),
    ("Shadowy Backstreet", 1),
    ("Island", 1),
    ("Hallowed Fountain", 2),
    ("Flooded Strand", 4),
    ("Polluted Delta", 4),
    ("Marsh Flats", 4),
];

pub(crate) const ESPER_SIDEBOARD: [(&str, u32); 8] = [
    ("Force of Negation", 2),
    ("Mystical Dispute", 2),
    ("Wrath of the Skies", 2),
    ("Fatal Push", 1),
    ("Celestial Purge", 3),
    ("Nihil Spellbomb", 1),
    ("High Noon", 2),
    ("Consign to Memory", 2),
];

/// Boros Ponza, mtgtop8 deck 924640: stefansson30952, 3-4 at MTGO Challenge
/// 32 on 15/12/26 (https://www.mtgtop8.com/event?e=95527&d=924640&f=MO).
pub(crate) const PONZA_MAIN: [(&str, u32); 19] = [
    ("Avengers Disassembled", 2),
    ("Castle Ardenvale", 1),
    ("Cleansing Wildfire", 4),
    ("Cori Mountain Monastery", 4),
    ("Platinum Emperion", 2),
    ("Erode", 4),
    ("Plains", 4),
    ("High Noon", 3),
    ("Madcap Experiment", 3),
    ("Mountain", 2),
    ("Price of Freedom", 4),
    ("Path to Exile", 4),
    ("Field of Ruin", 4),
    ("Demolition Field", 4),
    ("Wrath of the Skies", 4),
    ("Q, Stacking the Deck", 1),
    ("Sacred Foundry", 3),
    ("Solitude", 4),
    ("Sunken Citadel", 3),
];

pub(crate) const PONZA_SIDEBOARD: [(&str, u32); 8] = [
    ("High Noon", 1),
    ("Q, Stacking the Deck", 1),
    ("Containment Priest", 2),
    ("Drannith Magistrate", 2),
    ("Wrath of God", 1),
    ("Rest in Peace", 3),
    ("Orim's Chant", 2),
    ("Hexing Squelcher", 3),
];

/// Allosaurus Combo, mtgtop8 deck 924328: MynameisSylar, 5-8 at MTGO
/// Challenge 16 on 15/12/26 (https://www.mtgtop8.com/event?e=95481&d=924328&f=MO).
pub(crate) const ALLOSAURUS_MAIN: [(&str, u32); 28] = [
    ("Endurance", 1),
    ("Ghalta, Stampede Tyrant", 2),
    ("Hedge Maze", 3),
    ("Flooded Strand", 1),
    ("Summoner's Pact", 4),
    ("Planar Genesis", 4),
    ("Disciple of Freyalise", 2),
    ("Xenagos, God of Revels", 1),
    ("Allosaurus Rider", 4),
    ("Forest", 1),
    ("Island", 1),
    ("Griselbrand", 1),
    ("Generous Ent", 1),
    ("Eldritch Evolution", 4),
    ("Neoform", 4),
    ("Scalding Tarn", 1),
    ("Boseiju, Who Endures", 1),
    ("Breeding Pool", 2),
    ("Polluted Delta", 1),
    ("Wooded Foothills", 1),
    ("Ureni, the Song Unending", 1),
    ("Veil of Summer", 4),
    ("Atraxa, Grand Unifier", 1),
    ("Consign to Memory", 4),
    ("Pact of Negation", 3),
    ("Nourishing Shoal", 2),
    ("Misty Rainforest", 4),
    ("Hooting Mandrills", 1),
];

pub(crate) const ALLOSAURUS_SIDEBOARD: [(&str, u32); 7] = [
    ("Hooting Mandrills", 1),
    ("Elesh Norn, Grand Cenobite", 1),
    ("Mystical Dispute", 3),
    ("Abhorrent Oculus", 1),
    ("Gemstone Caverns", 2),
    ("Fanatic of Rhonas", 4),
    ("Test of Courage", 3),
];

/// Landless Belcher, mtgtop8 deck 923687: Felipe Alves, 5-8 at Final @
/// LigaFest 2026 (São Paulo, Brazil) on 13/12/26
/// (https://www.mtgtop8.com/event?e=95386&d=923687&f=MO).
pub(crate) const BELCHER_MAIN: [(&str, u32); 16] = [
    ("Fallaji Archaeologist", 4),
    ("Thundertrap Trainer", 4),
    ("Hydroelectric Specimen", 4),
    ("Tameshi, Reality Architect", 4),
    ("Lotus Bloom", 4),
    ("Goblin Charbelcher", 4),
    ("Spell Snare", 3),
    ("Disrupting Shoal", 4),
    ("Jwari Disruption", 4),
    ("Sink into Stupor", 4),
    ("Flare of Denial", 3),
    ("Force of Negation", 2),
    ("Whir of Invention", 4),
    ("Waterlogged Teachings", 4),
    ("Suppression Ray", 4),
    ("Sea Gate Restoration", 4),
];

pub(crate) const BELCHER_SIDEBOARD: [(&str, u32); 7] = [
    ("Tormod's Crypt", 1),
    ("Engineered Explosives", 3),
    ("Island", 1),
    ("Consign to Memory", 4),
    ("Into the Flood Maw", 2),
    ("Flusterstorm", 2),
    ("Mystical Dispute", 2),
];

/// Gruul Valakut (Valakut), mtgtop8 deck 923551: Policeman10, 3-4 at
/// Saturday Shambles - Forgotten_woods @ Endstep on 12/12/26
/// (https://www.mtgtop8.com/event?e=95370&d=923551&f=MO).
pub(crate) const VALAKUT_MAIN: [(&str, u32); 24] = [
    ("Genesis Device", 3),
    ("Mine Collapse", 3),
    ("Green Sun's Zenith", 4),
    ("Lightning Bolt", 4),
    ("Farseek", 4),
    ("Wrenn and Six", 4),
    ("Icetill Explorer", 1),
    ("Dryad of the Ilysian Grove", 1),
    ("Sakura-Tribe Elder", 1),
    ("Arboreal Grazer", 2),
    ("Hexhaven Invigorator", 4),
    ("Roiling Canopy", 1),
    ("Arid Mesa", 1),
    ("Yavimaya, Cradle of Growth", 1),
    ("Dryad Arbor", 1),
    ("Boseiju, Who Endures", 2),
    ("Forest", 2),
    ("Windswept Heath", 2),
    ("Mountain", 2),
    ("Sheltered Thicket", 2),
    ("Valakut, the Molten Pinnacle", 3),
    ("Stomping Ground", 4),
    ("Commercial District", 4),
    ("Wooded Foothills", 4),
];

pub(crate) const VALAKUT_SIDEBOARD: [(&str, u32); 7] = [
    ("Engineered Explosives", 2),
    ("Collector Ouphe", 1),
    ("Damping Sphere", 4),
    ("Endurance", 2),
    ("Guerrilla Gorilla", 1),
    ("Soulless Jailer", 2),
    ("Test of Courage", 3),
];

/// Burn (Red Deck Wins), mtgtop8 deck 924748: quinniac, 2nd at MTGO
/// Challenge 32 on 16/12/26
/// (https://www.mtgtop8.com/event?e=95540&d=924748&f=MO).
pub(crate) const BURN_MAIN: [(&str, u32); 21] = [
    ("Searing Blaze", 2),
    ("Rift Bolt", 4),
    ("Mishra's Bauble", 4),
    ("Seal of Fire", 4),
    ("Boltwave", 4),
    ("Skewer the Critics", 4),
    ("Lightning Bolt", 4),
    ("Lava Spike", 4),
    ("Goblin Guide", 1),
    ("Eidolon of the Great Revel", 2),
    ("Dragon's Rage Channeler", 4),
    ("Chandra's Incinerator", 4),
    ("Elegant Parlor", 1),
    ("Sacred Foundry", 1),
    ("Scalding Tarn", 1),
    ("Arid Mesa", 2),
    ("Wooded Foothills", 2),
    ("Bloodstained Mire", 2),
    ("Arena of Glory", 3),
    ("Mountain", 3),
    ("Barbarian Ring", 4),
];

pub(crate) const BURN_SIDEBOARD: [(&str, u32); 7] = [
    ("Deflecting Palm", 2),
    ("Leyline of the Void", 2),
    ("Magebane Lizard", 2),
    ("Lithomantic Barrage", 2),
    ("Roiling Vortex", 3),
    ("Smash to Smithereens", 2),
    ("Searing Blaze", 2),
];

/// Grixis Reanimator (Reanimator), mtgtop8 deck 924938: JPA93, 5-8 at MTGO
/// Challenge 32 on 17/12/26
/// (https://www.mtgtop8.com/event?e=95569&d=924938&f=MO).
pub(crate) const GRIXIS_MAIN: [(&str, u32); 22] = [
    ("Blood Crypt", 1),
    ("Emperor of Bones", 3),
    ("Faithless Looting", 4),
    ("Psychic Frog", 4),
    ("Watery Grave", 2),
    ("Thoughtseize", 4),
    ("Persist", 4),
    ("Raucous Theater", 1),
    ("Steam Vents", 1),
    ("Spell Pierce", 2),
    ("Scalding Tarn", 1),
    ("Undercity Sewers", 1),
    ("Unearth", 4),
    ("Fatal Push", 4),
    ("Archon of Cruelty", 4),
    ("Thundering Falls", 1),
    ("Polluted Delta", 4),
    ("Abhorrent Oculus", 4),
    ("Bloodstained Mire", 4),
    ("Thought Scour", 4),
    ("Snow-Covered Island", 1),
    ("Snow-Covered Swamp", 2),
];

pub(crate) const GRIXIS_SIDEBOARD: [(&str, u32); 10] = [
    ("Mystical Dispute", 1),
    ("Damping Sphere", 1),
    ("Pyroclasm", 1),
    ("Consign to Memory", 4),
    ("Vexing Bauble", 1),
    ("Spell Snare", 2),
    ("Force of Negation", 2),
    ("Meltdown", 1),
    ("Nihil Spellbomb", 1),
    ("Engineered Explosives", 1),
];

/// Eldrazi Aggro, mtgtop8 deck 922805: Oigres991, 5-8 at FNM Shambles -
/// Forgotten_woods @ Endstep on 11/12/26
/// (https://www.mtgtop8.com/event?e=95272&d=922805&f=MO).
pub(crate) const ELDRAZI_MAIN: [(&str, u32); 18] = [
    ("Thought-Knot Seer", 4),
    ("Devourer of Destiny", 4),
    ("Glaring Fleshraker", 4),
    ("It That Heralds the End", 4),
    ("Wastescape Battlemage", 2),
    ("Eldrazi Linebreaker", 4),
    ("Sire of Seven Deaths", 4),
    ("Chalice of the Void", 4),
    ("Kozilek's Command", 4),
    ("Dismember", 2),
    ("Forest", 1),
    ("Unclaimed Territory", 4),
    ("Cavern of Souls", 4),
    ("Wastes", 2),
    ("Eldrazi Temple", 4),
    ("Secluded Courtyard", 4),
    ("Ugin's Labyrinth", 4),
    ("Gemstone Caverns", 1),
];

pub(crate) const ELDRAZI_SIDEBOARD: [(&str, u32); 8] = [
    ("Wastescape Battlemage", 2),
    ("Dismember", 2),
    ("Trinisphere", 2),
    ("Warping Wail", 2),
    ("Disruptor Flute", 2),
    ("Vexing Bauble", 1),
    ("Relic of Progenitus", 2),
    ("The Stone Brain", 2),
];
