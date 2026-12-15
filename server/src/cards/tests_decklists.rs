use crate::deck::loader::DeckEntry;

pub(super) const BOROS_MAIN: [(&str, u32); 20] = [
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

pub(super) const BOROS_SIDEBOARD: [(&str, u32); 10] = [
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

pub(super) const TRON_MAIN: [(&str, u32); 20] = [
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

pub(super) const TRON_SIDEBOARD: [(&str, u32); 12] = [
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

pub(super) fn entries(deck: &[(&str, u32)]) -> Vec<DeckEntry> {
    deck.iter()
        .map(|(name, count)| DeckEntry {
            card_name: (*name).into(),
            count: *count,
        })
        .collect()
}
