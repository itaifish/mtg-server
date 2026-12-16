import type { DecklistEntry } from '@mtg-server/client';

export interface Deck {
	decklist: DecklistEntry[];
	sideboard: DecklistEntry[];
}

function entries(list: [string, number][]): DecklistEntry[] {
	return list.map(([cardName, count]) => ({ cardName, count }));
}

/// Boros Energy (caquaa) as frozen in DECKS.md.
export const BOROS_ENERGY: Deck = {
	decklist: entries([
		['Ajani, Nacatl Pariah', 4],
		['Arena of Glory', 3],
		['Elegant Parlor', 2],
		['Blood Moon', 1],
		['Captain James T. Kirk', 3],
		['Flooded Strand', 3],
		['Galvanic Discharge', 4],
		['Goblin Bombardment', 3],
		['Guide of Souls', 4],
		['Lightning Bolt', 2],
		['Marsh Flats', 4],
		['Ragavan, Nimble Pilferer', 4],
		['Ocelot Pride', 4],
		['Sacred Foundry', 3],
		['Plains', 3],
		['Seasoned Pyromancer', 3],
		['Thraben Charm', 1],
		['Voice of Victory', 4],
		['Mountain', 1],
		['Arid Mesa', 4],
	]),
	sideboard: entries([
		['Blood Moon', 2],
		['Sanctifier en-Vec', 2],
		['Celestial Purge', 1],
		['High Noon', 2],
		['Obsidian Charmaw', 2],
		['Prismatic Ending', 1],
		['Rest in Peace', 1],
		['Wrath of the Skies', 2],
		['Wear // Tear', 1],
		["Orim's Chant", 1],
	]),
};

/// Eldrazi Tron (Jumba) as frozen in DECKS.md.
export const ELDRAZI_TRON: Deck = {
	decklist: entries([
		['All Is Dust', 1],
		['Chalice of the Void', 1],
		['Trinisphere', 1],
		['Dismember', 2],
		['Expedition Map', 4],
		['Ugin, Eye of the Storms', 4],
		['Karn, the Great Creator', 4],
		["Kozilek's Command", 4],
		['Mind Stone', 4],
		['Ulamog, the Ceaseless Hunger', 2],
		['Glaring Fleshraker', 3],
		['Devourer of Destiny', 4],
		['Thought-Knot Seer', 4],
		['Swamp', 1],
		['Wastes', 1],
		["Ugin's Labyrinth", 4],
		["Urza's Mine", 4],
		["Urza's Power Plant", 4],
		['Eldrazi Temple', 4],
		["Urza's Tower", 4],
	]),
	sideboard: entries([
		['Walking Ballista', 1],
		['Disruptor Flute', 4],
		['The Filigree Sylex', 1],
		['Extinguisher Battleship', 1],
		["Grafdigger's Cage", 1],
		['Sundering Titan', 1],
		['Liquimetal Coating', 1],
		['Ensnaring Bridge', 1],
		['The Stone Brain', 1],
		["Tormod's Crypt", 1],
		['Torpor Orb', 1],
		['Trinisphere', 1],
	]),
};

/// Pinnacle Affinity (mtgtop8 deck 923679) as frozen in
/// server/src/cards/tests_decklists.rs.
export const PINNACLE_AFFINITY: Deck = {
	decklist: entries([
		['Arcbound Ravager', 1],
		['Emry, Lurker of the Loch', 2],
		['Pinnacle Emissary', 4],
		['Kappa Cannoneer', 4],
		['Salvage Titan', 2],
		['Krang, Master Mind', 1],
		["Mishra's Bauble", 4],
		["Tormod's Crypt", 4],
		['Engineered Explosives', 4],
		['Claws of Gix', 4],
		['Welding Jar', 1],
		['Mox Opal', 4],
		['Pithing Needle', 1],
		['Shadowspear', 1],
		['Skateboard', 1],
		['Sink into Stupor', 1],
		["Urza's Saga", 4],
		['Weapons Manufacturing', 4],
		['Steam Vents', 2],
		['Spirebluff Canal', 4],
		['Island', 3],
		['Fiery Islet', 2],
		['Shivan Reef', 2],
	]),
	sideboard: entries([
		['Vexing Bauble', 1],
		['Consign to Memory', 3],
		['Galvanic Blast', 2],
		['Shattering Spree', 1],
		['Damping Sphere', 2],
		['Whipflare', 2],
		['Blood Moon', 1],
		['Metallic Rebuke', 3],
	]),
};

/// Rakdos Delirium (mtgtop8 deck 923565) as frozen in
/// server/src/cards/tests_decklists.rs.
export const RAKDOS_DELIRIUM: Deck = {
	decklist: entries([
		['Street Wraith', 4],
		['Troll of Khazad-dûm', 1],
		['Nethergoyf', 4],
		["Detective's Phoenix", 4],
		['Fear of Missing Out', 4],
		['Moonshadow', 4],
		['Dark Matter Manipulator', 4],
		["Mishra's Bauble", 4],
		['Nihil Spellbomb', 1],
		['Fatal Push', 2],
		['Lightning Bolt', 4],
		['Thoughtseize', 4],
		['Kaito, Bane of Nightmares', 2],
		['Swamp', 2],
		['Blood Crypt', 3],
		['Watery Grave', 1],
		['Bloodstained Mire', 4],
		['Polluted Delta', 4],
		['Marsh Flats', 2],
		['Raucous Theater', 1],
		['Undercity Sewers', 1],
	]),
	sideboard: entries([
		['Fatal Push', 2],
		['Liliana of the Veil', 1],
		['Ob Nixilis, the Adversary', 1],
		['Glistening Deluge', 2],
		['Consign to Memory', 3],
		['Vexing Bauble', 1],
		['End of the Hunt', 1],
		['Leyline of the Void', 3],
		['Meltdown', 1],
	]),
};

/// Azorius Control (mtgtop8 deck 923678) as frozen in
/// server/src/cards/tests_decklists.rs.
export const AZORIUS_CONTROL: Deck = {
	decklist: entries([
		['Preordain', 2],
		['Polluted Delta', 2],
		["Day's Undoing", 4],
		['Otawara, Soaring City', 1],
		['Geier Reach Sanitarium', 1],
		["Orim's Chant", 4],
		['Monumental Henge', 1],
		['Meticulous Archive', 2],
		['Isochron Scepter', 1],
		['Plains', 2],
		['Narset, Parter of Veils', 4],
		['Hallowed Fountain', 2],
		['Godless Shrine', 1],
		['Flooded Strand', 4],
		['Erode', 2],
		['Prismatic Ending', 3],
		['Razorgrass Ambush', 1],
		['Celestial Colonnade', 1],
		['Sink into Stupor', 1],
		['Solitude', 4],
		['Teferi, Time Raveler', 4],
		['Thundering Falls', 1],
		['Arid Mesa', 3],
		['Silence', 4],
		['Wrath of the Skies', 3],
		['Island', 2],
	]),
	sideboard: entries([
		['Consign to Memory', 4],
		['Mystical Dispute', 3],
		['Sanctifier en-Vec', 3],
		['Sanctum Prelate', 3],
		['Supreme Verdict', 2],
	]),
};

/// Izzet Prowess (mtgtop8 deck 922813) as frozen in
/// server/src/cards/tests_decklists.rs.
export const IZZET_PROWESS: Deck = {
	decklist: entries([
		['Scalding Tarn', 3],
		['Preordain', 4],
		['Cori-Steel Cutter', 4],
		["Dragon's Rage Channeler", 4],
		['Expressive Iteration', 3],
		['Fiery Islet', 2],
		['Mutagenic Growth', 4],
		['Mountain', 3],
		['Monastery Swiftspear', 4],
		["Mishra's Bauble", 4],
		['Slickshot Show-Off', 4],
		['Bloodstained Mire', 3],
		['Lightning Bolt', 4],
		['Arid Mesa', 3],
		['Violent Urge', 3],
		['Steam Vents', 3],
		['Thundering Falls', 1],
		['Lava Dart', 4],
	]),
	sideboard: entries([
		['Consign to Memory', 3],
		['Into the Flood Maw', 2],
		["Tormod's Crypt", 2],
		['Mystical Dispute', 1],
		['Spell Pierce', 2],
		['Meltdown', 1],
		['Unholy Heat', 4],
	]),
};

/// Esper Blink (mtgtop8 deck 922814) as frozen in
/// server/src/cards/tests_decklists.rs.
export const ESPER_BLINK: Deck = {
	decklist: entries([
		['Solitude', 4],
		['Overlord of the Balemurk', 4],
		['Ephemerate', 2],
		['Marsh Flats', 4],
		['Flooded Strand', 4],
		['Flickerwisp', 3],
		['Shadowy Backstreet', 1],
		['Fatal Push', 4],
		['Plains', 2],
		['Thoughtseize', 4],
		['Meticulous Archive', 1],
		['Watery Grave', 1],
		['Witch Enchanter', 4],
		['Teferi, Time Raveler', 2],
		['Swamp', 1],
		['Boggart Trawler', 1],
		['Hallowed Fountain', 1],
		['Polluted Delta', 1],
		['Undercity Sewers', 1],
		['Godless Shrine', 2],
		['Emperor of Bones', 3],
		['Phelia, Exuberant Shepherd', 4],
		['Quantum Riddler', 4],
		['Pest Control', 2],
	]),
	sideboard: entries([
		['Teferi, Time Raveler', 1],
		['Consign to Memory', 4],
		['Wrath of the Skies', 3],
		['High Noon', 3],
		['Sanctifier en-Vec', 2],
		['Damping Sphere', 2],
	]),
};

/// Dimir Control (mtgtop8 deck 924234) as frozen in
/// server/src/cards/tests_decklists.rs.
export const DIMIR_CONTROL: Deck = {
	decklist: entries([
		['Preordain', 1],
		['Drown in the Loch', 1],
		['Kaito, Bane of Nightmares', 1],
		['Cling to Dust', 1],
		['Sink into Stupor', 2],
		['Spell Snare', 2],
		['Counterspell', 3],
		['Force of Negation', 4],
		['Fatal Push', 4],
		['Thoughtseize', 4],
		['Harbinger of the Seas', 1],
		['Murktide Regent', 1],
		['Orcish Bowmasters', 2],
		['Tamiyo, Inquisitive Student', 2],
		['Subtlety', 3],
		['Quantum Riddler', 4],
		['Psychic Frog', 4],
		['Otawara, Soaring City', 1],
		['Marsh Flats', 1],
		['Flooded Strand', 1],
		['Swamp', 1],
		["Theorist's Sanctum", 1],
		['Undercity Sewers', 2],
		['Island', 2],
		['Bloodstained Mire', 3],
		['Polluted Delta', 4],
		['Watery Grave', 4],
	]),
	sideboard: entries([
		['Toxic Deluge', 1],
		['Mystical Dispute', 3],
		['Leyline of the Void', 4],
		['Engineered Explosives', 1],
		['Consign to Memory', 4],
		['Harbinger of the Seas', 2],
	]),
};

/// Ruby Storm (mtgtop8 deck 924454) as frozen in
/// server/src/cards/tests_decklists.rs.
export const RUBY_STORM: Deck = {
	decklist: entries([
		['Scalding Tarn', 2],
		["Artist's Talent", 1],
		['Blood Crypt', 1],
		['Ruby Medallion', 4],
		['Elegant Parlor', 1],
		['Ral, Monsoon Mage', 4],
		['Hex Magic', 4],
		['Past in Flames', 3],
		['Raucous Theater', 1],
		['Pyretic Ritual', 4],
		['Manamorphose', 4],
		['Reckless Impulse', 4],
		['Desperate Ritual', 4],
		['Bloodstained Mire', 3],
		['Sacred Foundry', 1],
		['Twinned Vision', 2],
		['Valakut Awakening', 2],
		['Wish', 2],
		['Arid Mesa', 3],
		["Wrenn's Resolve", 4],
		['Wooded Foothills', 3],
		['Mountain', 3],
	]),
	sideboard: entries([
		['Past in Flames', 1],
		['Grapeshot', 1],
		['Empty the Warrens', 1],
		['Prismatic Ending', 4],
		['Wear // Tear', 3],
		['Thoughtseize', 4],
		["Brotherhood's End", 1],
	]),
};

/// Amulet Titan (mtgtop8 deck 924449) as frozen in
/// server/src/cards/tests_decklists.rs.
export const AMULET_TITAN: Deck = {
	decklist: entries([
		['Arboreal Grazer', 4],
		['Tolaria West', 1],
		['Scapeshift', 3],
		["Summoner's Pact", 1],
		['Crumbling Vestige', 4],
		['Simic Growth Chamber', 4],
		['Echoing Deeps', 1],
		['Primeval Titan', 4],
		['Hanweir Battlements', 1],
		['Mirrorpool', 1],
		['Gruul Turf', 4],
		["Green Sun's Zenith", 4],
		['Forest', 3],
		['Spelunking', 4],
		['Cultivator Colossus', 1],
		["Urza's Saga", 4],
		['Amulet of Vigor', 4],
		['Boseiju, Who Endures', 3],
		['Otawara, Soaring City', 1],
		['Dryad Arbor', 1],
		['Vesuva', 1],
		['Yavimaya, Cradle of Growth', 1],
		['Roiling Canopy', 1],
		['Genesis Device', 3],
		['Sakura-Tribe Scout', 1],
	]),
	sideboard: entries([
		['Skyline Cascade', 1],
		['Dismember', 3],
		['Trinisphere', 2],
		['Ba Sing Se', 1],
		['Relic of Progenitus', 2],
		['Force of Vigor', 2],
		['Choke', 1],
		['Boil', 1],
		['Firespout', 2],
	]),
};

/// Living End (mtgtop8 deck 924330) as frozen in
/// server/src/cards/tests_decklists.rs.
export const LIVING_END: Deck = {
	decklist: entries([
		['Thundering Falls', 1],
		['Colossal Skyturtle', 1],
		['Temple Garden', 1],
		['Endurance', 4],
		['Street Wraith', 4],
		['Stomping Ground', 1],
		['Generous Ent', 3],
		['Hedge Maze', 1],
		['Steam Vents', 1],
		['Shardless Agent', 4],
		['Sacred Foundry', 1],
		['Oliphaunt', 4],
		['Misty Rainforest', 4],
		['Seasoned Cryomancer', 2],
		['Living End', 3],
		['Sink into Stupor', 1],
		['Island', 1],
		['Forest', 1],
		['Force of Negation', 4],
		['Striped Riverwinder', 2],
		['Subtlety', 4],
		['Commercial District', 1],
		['Breeding Pool', 1],
		['Valakut Awakening', 1],
		['Violent Outburst', 4],
		['Waker of Waves', 1],
		['Wistfulness', 4],
	]),
	sideboard: entries([
		["Brotherhood's End", 1],
		['Clarion Conqueror', 3],
		['Force of Vigor', 3],
		['Inevitable Betrayal', 2],
		['Mystical Dispute', 4],
		['Teferi, Time Raveler', 2],
	]),
};

export function cardCount(list: DecklistEntry[]): number {
	return list.reduce((sum, entry) => sum + (entry.count ?? 0), 0);
}
