export interface PresetDeck {
  id: string;
  name: string;
  /** Plain text in the deck builder format, with the sideboard after a "Sideboard" line. */
  text: string;
}

const BOROS_ENERGY = `4 Ajani, Nacatl Pariah
3 Arena of Glory
2 Elegant Parlor
1 Blood Moon
3 Captain James T. Kirk
3 Flooded Strand
4 Galvanic Discharge
3 Goblin Bombardment
4 Guide of Souls
2 Lightning Bolt
4 Marsh Flats
4 Ragavan, Nimble Pilferer
4 Ocelot Pride
3 Sacred Foundry
3 Plains
3 Seasoned Pyromancer
1 Thraben Charm
4 Voice of Victory
1 Mountain
4 Arid Mesa
Sideboard
2 Blood Moon
2 Sanctifier en-Vec
1 Celestial Purge
2 High Noon
2 Obsidian Charmaw
1 Prismatic Ending
1 Rest in Peace
2 Wrath of the Skies
1 Wear // Tear
1 Orim's Chant`;

const ELDRAZI_TRON = `1 All Is Dust
1 Chalice of the Void
1 Trinisphere
2 Dismember
4 Expedition Map
4 Ugin, Eye of the Storms
4 Karn, the Great Creator
4 Kozilek's Command
4 Mind Stone
2 Ulamog, the Ceaseless Hunger
3 Glaring Fleshraker
4 Devourer of Destiny
4 Thought-Knot Seer
1 Swamp
1 Wastes
4 Ugin's Labyrinth
4 Urza's Mine
4 Urza's Power Plant
4 Eldrazi Temple
4 Urza's Tower
Sideboard
1 Walking Ballista
4 Disruptor Flute
1 The Filigree Sylex
1 Extinguisher Battleship
1 Grafdigger's Cage
1 Sundering Titan
1 Liquimetal Coating
1 Ensnaring Bridge
1 The Stone Brain
1 Tormod's Crypt
1 Torpor Orb
1 Trinisphere`;

/** The two Modern decks the project targets, as their plain text exports. */
export const PRESET_DECKS: readonly PresetDeck[] = [
  { id: 'boros-energy', name: 'Boros Energy (caquaa)', text: BOROS_ENERGY },
  { id: 'eldrazi-tron', name: 'Eldrazi Tron (Jumba)', text: ELDRAZI_TRON },
];
