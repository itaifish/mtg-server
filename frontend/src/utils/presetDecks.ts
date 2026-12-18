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

const PINNACLE_AFFINITY = `1 Arcbound Ravager
2 Emry, Lurker of the Loch
4 Pinnacle Emissary
4 Kappa Cannoneer
2 Salvage Titan
1 Krang, Master Mind
4 Mishra's Bauble
4 Tormod's Crypt
4 Engineered Explosives
4 Claws of Gix
1 Welding Jar
4 Mox Opal
1 Pithing Needle
1 Shadowspear
1 Skateboard
1 Sink into Stupor
4 Urza's Saga
4 Weapons Manufacturing
2 Steam Vents
4 Spirebluff Canal
3 Island
2 Fiery Islet
2 Shivan Reef
Sideboard
1 Vexing Bauble
3 Consign to Memory
2 Galvanic Blast
1 Shattering Spree
2 Damping Sphere
2 Whipflare
1 Blood Moon
3 Metallic Rebuke`;

const RAKDOS_DELIRIUM = `4 Street Wraith
1 Troll of Khazad-dûm
4 Nethergoyf
4 Detective's Phoenix
4 Fear of Missing Out
4 Moonshadow
4 Dark Matter Manipulator
4 Mishra's Bauble
1 Nihil Spellbomb
2 Fatal Push
4 Lightning Bolt
4 Thoughtseize
2 Kaito, Bane of Nightmares
2 Swamp
3 Blood Crypt
1 Watery Grave
4 Bloodstained Mire
4 Polluted Delta
2 Marsh Flats
1 Raucous Theater
1 Undercity Sewers
Sideboard
2 Fatal Push
1 Liliana of the Veil
1 Ob Nixilis, the Adversary
2 Glistening Deluge
3 Consign to Memory
1 Vexing Bauble
1 End of the Hunt
3 Leyline of the Void
1 Meltdown`;

const AZORIUS_CONTROL = `2 Preordain
2 Polluted Delta
4 Day's Undoing
1 Otawara, Soaring City
1 Geier Reach Sanitarium
4 Orim's Chant
1 Monumental Henge
2 Meticulous Archive
1 Isochron Scepter
2 Plains
4 Narset, Parter of Veils
2 Hallowed Fountain
1 Godless Shrine
4 Flooded Strand
2 Erode
3 Prismatic Ending
1 Razorgrass Ambush
1 Celestial Colonnade
1 Sink into Stupor
4 Solitude
4 Teferi, Time Raveler
1 Thundering Falls
3 Arid Mesa
4 Silence
3 Wrath of the Skies
2 Island
Sideboard
4 Consign to Memory
3 Mystical Dispute
3 Sanctifier en-Vec
3 Sanctum Prelate
2 Supreme Verdict`;

const IZZET_PROWESS = `3 Scalding Tarn
4 Preordain
4 Cori-Steel Cutter
4 Dragon's Rage Channeler
3 Expressive Iteration
2 Fiery Islet
4 Mutagenic Growth
3 Mountain
4 Monastery Swiftspear
4 Mishra's Bauble
4 Slickshot Show-Off
3 Bloodstained Mire
4 Lightning Bolt
3 Arid Mesa
3 Violent Urge
3 Steam Vents
1 Thundering Falls
4 Lava Dart
Sideboard
3 Consign to Memory
2 Into the Flood Maw
2 Tormod's Crypt
1 Mystical Dispute
2 Spell Pierce
1 Meltdown
4 Unholy Heat`;

const ESPER_BLINK = `4 Solitude
4 Overlord of the Balemurk
2 Ephemerate
4 Marsh Flats
4 Flooded Strand
3 Flickerwisp
1 Shadowy Backstreet
4 Fatal Push
2 Plains
4 Thoughtseize
1 Meticulous Archive
1 Watery Grave
4 Witch Enchanter
2 Teferi, Time Raveler
1 Swamp
1 Boggart Trawler
1 Hallowed Fountain
1 Polluted Delta
1 Undercity Sewers
2 Godless Shrine
3 Emperor of Bones
4 Phelia, Exuberant Shepherd
4 Quantum Riddler
2 Pest Control
Sideboard
1 Teferi, Time Raveler
4 Consign to Memory
3 Wrath of the Skies
3 High Noon
2 Sanctifier en-Vec
2 Damping Sphere`;

const DIMIR_CONTROL = `1 Preordain
1 Drown in the Loch
1 Kaito, Bane of Nightmares
1 Cling to Dust
2 Sink into Stupor
2 Spell Snare
3 Counterspell
4 Force of Negation
4 Fatal Push
4 Thoughtseize
1 Harbinger of the Seas
1 Murktide Regent
2 Orcish Bowmasters
2 Tamiyo, Inquisitive Student
3 Subtlety
4 Quantum Riddler
4 Psychic Frog
1 Otawara, Soaring City
1 Marsh Flats
1 Flooded Strand
1 Swamp
1 Theorist's Sanctum
2 Undercity Sewers
2 Island
3 Bloodstained Mire
4 Polluted Delta
4 Watery Grave
Sideboard
1 Toxic Deluge
3 Mystical Dispute
4 Leyline of the Void
1 Engineered Explosives
4 Consign to Memory
2 Harbinger of the Seas`;

const RUBY_STORM = `2 Scalding Tarn
1 Artist's Talent
1 Blood Crypt
4 Ruby Medallion
1 Elegant Parlor
4 Ral, Monsoon Mage
4 Hex Magic
3 Past in Flames
1 Raucous Theater
4 Pyretic Ritual
4 Manamorphose
4 Reckless Impulse
4 Desperate Ritual
3 Bloodstained Mire
1 Sacred Foundry
2 Twinned Vision
2 Valakut Awakening
2 Wish
3 Arid Mesa
4 Wrenn's Resolve
3 Wooded Foothills
3 Mountain
Sideboard
1 Past in Flames
1 Grapeshot
1 Empty the Warrens
4 Prismatic Ending
3 Wear // Tear
4 Thoughtseize
1 Brotherhood's End`;

const AMULET_TITAN = `4 Arboreal Grazer
1 Tolaria West
3 Scapeshift
1 Summoner's Pact
4 Crumbling Vestige
4 Simic Growth Chamber
1 Echoing Deeps
4 Primeval Titan
1 Hanweir Battlements
1 Mirrorpool
4 Gruul Turf
4 Green Sun's Zenith
3 Forest
4 Spelunking
1 Cultivator Colossus
4 Urza's Saga
4 Amulet of Vigor
3 Boseiju, Who Endures
1 Otawara, Soaring City
1 Dryad Arbor
1 Vesuva
1 Yavimaya, Cradle of Growth
1 Roiling Canopy
3 Genesis Device
1 Sakura-Tribe Scout
Sideboard
1 Skyline Cascade
3 Dismember
2 Trinisphere
1 Ba Sing Se
2 Relic of Progenitus
2 Force of Vigor
1 Choke
1 Boil
2 Firespout`;

const LIVING_END = `1 Thundering Falls
1 Colossal Skyturtle
1 Temple Garden
4 Endurance
4 Street Wraith
1 Stomping Ground
3 Generous Ent
1 Hedge Maze
1 Steam Vents
4 Shardless Agent
1 Sacred Foundry
4 Oliphaunt
4 Misty Rainforest
2 Seasoned Cryomancer
3 Living End
1 Sink into Stupor
1 Island
1 Forest
4 Force of Negation
2 Striped Riverwinder
4 Subtlety
1 Commercial District
1 Breeding Pool
1 Valakut Awakening
4 Violent Outburst
1 Waker of Waves
4 Wistfulness
Sideboard
1 Brotherhood's End
3 Clarion Conqueror
3 Force of Vigor
2 Inevitable Betrayal
4 Mystical Dispute
2 Teferi, Time Raveler`;

const INSTANT_REANIMATOR = `4 Ephemerate
2 Faithful Mending
3 Fallaji Archaeologist
4 Polluted Delta
1 Hallowed Fountain
1 Meticulous Archive
4 Marsh Flats
1 Island
2 Griselbrand
1 Watery Grave
1 Plains
4 Goryo's Vengeance
2 Prismatic Ending
1 Shadowy Backstreet
1 Overgrown Tomb
1 Swamp
3 Flooded Strand
1 Undercity Sewers
1 Godless Shrine
4 Thoughtseize
4 Solitude
1 March of Otherworldly Light
4 Atraxa, Grand Unifier
1 Quantum Riddler
2 Force of Negation
4 Psychic Frog
1 Otherworldly Gaze
1 Superior Spider-Man
Sideboard
2 Quantum Riddler
3 Consign to Memory
3 Mystical Dispute
3 Wrath of the Skies
1 Teferi, Time Raveler
1 Celestial Purge
1 Spell Snare
1 The Theorist, Jace Beleren`;

const DOMAIN_ZOO = `3 Phelia, Exuberant Shepherd
4 Territorial Kavu
4 Scion of Draco
4 Lightning Bolt
2 Arena of Glory
4 Flooded Strand
1 Mountain
1 Plains
1 Temple Garden
4 Wooded Foothills
2 Steam Vents
1 Thundering Falls
4 Arid Mesa
1 Indatha Triome
4 Leyline Binding
1 Consign to Memory
4 Quantum Riddler
1 Blood Crypt
4 Leyline of the Guildpact
1 Lush Portico
1 Pest Control
3 Stubborn Denial
4 Ragavan, Nimble Pilferer
1 Teferi, Time Raveler
Sideboard
3 Consign to Memory
1 Teferi, Time Raveler
3 Mystical Dispute
2 Wear // Tear
2 Obsidian Charmaw
2 Wrath of the Skies
1 Rest in Peace
1 Brotherhood's End`;

const CHORD_TOOLBOX = `4 Ajani, Nacatl Pariah
3 Carrion Feeder
4 Cauldron Familiar
2 Delighted Halfling
1 Endurance
4 Gilded Goose
1 Haywire Mite
4 Samwise Gamgee
1 Yawgmoth, Thran Physician
3 Young Wolf
4 Chord of Calling
4 Birthing Ritual
3 Goblin Bombardment
2 Boseiju, Who Endures
3 City of Brass
1 Dryad Arbor
1 Forest
1 Godless Shrine
1 Lush Portico
2 Overgrown Tomb
1 Stomping Ground
1 Temple Garden
4 Verdant Catacombs
4 Windswept Heath
1 Wooded Foothills
Sideboard
1 Endurance
1 Abrupt Decay
1 Boromir, Warden of the Tower
1 Dewdrop Cure
1 Fatal Push
2 Force of Vigor
1 Gaddock Teeg
1 Grist, the Hunger Tide
1 Prismatic Ending
1 Sanctifier en-Vec
1 Skyclave Apparition
2 Thoughtseize
1 Vexing Bauble`;

const ESPER_CONTROL = `1 Teferi, Time Raveler
1 Cling to Dust
1 Spell Snare
1 Strix Serenade
2 Consign to Memory
2 Ephemerate
3 No More Lies
4 Prismatic Ending
4 Thoughtseize
2 Ketramose, the New Dawn
4 Solitude
4 Quantum Riddler
4 Psychic Frog
4 Phelia, Exuberant Shepherd
1 Godless Shrine
1 Meticulous Archive
1 River of Tears
1 Watery Grave
1 Undercity Sewers
1 Swamp
1 Plains
1 Shadowy Backstreet
1 Island
2 Hallowed Fountain
4 Flooded Strand
4 Polluted Delta
4 Marsh Flats
Sideboard
2 Force of Negation
2 Mystical Dispute
2 Wrath of the Skies
1 Fatal Push
3 Celestial Purge
1 Nihil Spellbomb
2 High Noon
2 Consign to Memory`;

const BOROS_PONZA = `2 Avengers Disassembled
1 Castle Ardenvale
4 Cleansing Wildfire
4 Cori Mountain Monastery
2 Platinum Emperion
4 Erode
4 Plains
3 High Noon
3 Madcap Experiment
2 Mountain
4 Price of Freedom
4 Path to Exile
4 Field of Ruin
4 Demolition Field
4 Wrath of the Skies
1 Q, Stacking the Deck
3 Sacred Foundry
4 Solitude
3 Sunken Citadel
Sideboard
1 High Noon
1 Q, Stacking the Deck
2 Containment Priest
2 Drannith Magistrate
1 Wrath of God
3 Rest in Peace
2 Orim's Chant
3 Hexing Squelcher`;

const ALLOSAURUS_COMBO = `1 Endurance
2 Ghalta, Stampede Tyrant
3 Hedge Maze
1 Flooded Strand
4 Summoner's Pact
4 Planar Genesis
2 Disciple of Freyalise
1 Xenagos, God of Revels
4 Allosaurus Rider
1 Forest
1 Island
1 Griselbrand
1 Generous Ent
4 Eldritch Evolution
4 Neoform
1 Scalding Tarn
1 Boseiju, Who Endures
2 Breeding Pool
1 Polluted Delta
1 Wooded Foothills
1 Ureni, the Song Unending
4 Veil of Summer
1 Atraxa, Grand Unifier
4 Consign to Memory
3 Pact of Negation
2 Nourishing Shoal
4 Misty Rainforest
1 Hooting Mandrills
Sideboard
1 Hooting Mandrills
1 Elesh Norn, Grand Cenobite
3 Mystical Dispute
1 Abhorrent Oculus
2 Gemstone Caverns
4 Fanatic of Rhonas
3 Test of Courage`;

const LANDLESS_BELCHER = `4 Fallaji Archaeologist
4 Thundertrap Trainer
4 Hydroelectric Specimen
4 Tameshi, Reality Architect
4 Lotus Bloom
4 Goblin Charbelcher
3 Spell Snare
4 Disrupting Shoal
4 Jwari Disruption
4 Sink into Stupor
3 Flare of Denial
2 Force of Negation
4 Whir of Invention
4 Waterlogged Teachings
4 Suppression Ray
4 Sea Gate Restoration
Sideboard
1 Tormod's Crypt
3 Engineered Explosives
1 Island
4 Consign to Memory
2 Into the Flood Maw
2 Flusterstorm
2 Mystical Dispute`;

const GRUUL_VALAKUT = `3 Genesis Device
3 Mine Collapse
4 Green Sun's Zenith
4 Lightning Bolt
4 Farseek
4 Wrenn and Six
1 Icetill Explorer
1 Dryad of the Ilysian Grove
1 Sakura-Tribe Elder
2 Arboreal Grazer
4 Hexhaven Invigorator
1 Roiling Canopy
1 Arid Mesa
1 Yavimaya, Cradle of Growth
1 Dryad Arbor
2 Boseiju, Who Endures
2 Forest
2 Windswept Heath
2 Mountain
2 Sheltered Thicket
3 Valakut, the Molten Pinnacle
4 Stomping Ground
4 Commercial District
4 Wooded Foothills
Sideboard
2 Engineered Explosives
1 Collector Ouphe
4 Damping Sphere
2 Endurance
1 Guerrilla Gorilla
2 Soulless Jailer
3 Test of Courage`;

const BURN = `2 Searing Blaze
4 Rift Bolt
4 Mishra's Bauble
4 Seal of Fire
4 Boltwave
4 Skewer the Critics
4 Lightning Bolt
4 Lava Spike
1 Goblin Guide
2 Eidolon of the Great Revel
4 Dragon's Rage Channeler
4 Chandra's Incinerator
1 Elegant Parlor
1 Sacred Foundry
1 Scalding Tarn
2 Arid Mesa
2 Wooded Foothills
2 Bloodstained Mire
3 Arena of Glory
3 Mountain
4 Barbarian Ring
Sideboard
2 Deflecting Palm
2 Leyline of the Void
2 Magebane Lizard
2 Lithomantic Barrage
3 Roiling Vortex
2 Smash to Smithereens
2 Searing Blaze`;

const GRIXIS_REANIMATOR = `1 Blood Crypt
3 Emperor of Bones
4 Faithless Looting
4 Psychic Frog
2 Watery Grave
4 Thoughtseize
4 Persist
1 Raucous Theater
1 Steam Vents
2 Spell Pierce
1 Scalding Tarn
1 Undercity Sewers
4 Unearth
4 Fatal Push
4 Archon of Cruelty
1 Thundering Falls
4 Polluted Delta
4 Abhorrent Oculus
4 Bloodstained Mire
4 Thought Scour
1 Snow-Covered Island
2 Snow-Covered Swamp
Sideboard
1 Mystical Dispute
1 Damping Sphere
1 Pyroclasm
4 Consign to Memory
1 Vexing Bauble
2 Spell Snare
2 Force of Negation
1 Meltdown
1 Nihil Spellbomb
1 Engineered Explosives`;

/** The Modern decks the server plays in full, as their plain text exports. */
const ELDRAZI_AGGRO = `4 Thought-Knot Seer
4 Devourer of Destiny
4 Glaring Fleshraker
4 It That Heralds the End
2 Wastescape Battlemage
4 Eldrazi Linebreaker
4 Sire of Seven Deaths
4 Chalice of the Void
4 Kozilek's Command
2 Dismember
1 Forest
4 Unclaimed Territory
4 Cavern of Souls
2 Wastes
4 Eldrazi Temple
4 Secluded Courtyard
4 Ugin's Labyrinth
1 Gemstone Caverns
Sideboard
2 Wastescape Battlemage
2 Dismember
2 Trinisphere
2 Warping Wail
2 Disruptor Flute
1 Vexing Bauble
2 Relic of Progenitus
2 The Stone Brain`;

export const PRESET_DECKS: readonly PresetDeck[] = [
  { id: 'boros-energy', name: 'Boros Energy (caquaa)', text: BOROS_ENERGY },
  { id: 'eldrazi-tron', name: 'Eldrazi Tron (Jumba)', text: ELDRAZI_TRON },
  { id: 'pinnacle-affinity', name: 'Pinnacle Affinity', text: PINNACLE_AFFINITY },
  { id: 'rakdos-delirium', name: 'Rakdos Delirium', text: RAKDOS_DELIRIUM },
  { id: 'azorius-control', name: 'Azorius Control', text: AZORIUS_CONTROL },
  { id: 'izzet-prowess', name: 'Izzet Prowess', text: IZZET_PROWESS },
  { id: 'esper-blink', name: 'Esper Blink', text: ESPER_BLINK },
  { id: 'dimir-control', name: 'Dimir Control', text: DIMIR_CONTROL },
  { id: 'ruby-storm', name: 'Ruby Storm', text: RUBY_STORM },
  { id: 'amulet-titan', name: 'Amulet Titan', text: AMULET_TITAN },
  { id: 'living-end', name: 'Living End', text: LIVING_END },
  { id: 'instant-reanimator', name: 'Instant Reanimator', text: INSTANT_REANIMATOR },
  { id: 'domain-zoo', name: 'Domain Zoo', text: DOMAIN_ZOO },
  { id: 'chord-toolbox', name: 'Chord Toolbox', text: CHORD_TOOLBOX },
  { id: 'esper-control', name: 'Esper Control', text: ESPER_CONTROL },
  { id: 'boros-ponza', name: 'Boros Ponza', text: BOROS_PONZA },
  { id: 'allosaurus-combo', name: 'Allosaurus Combo', text: ALLOSAURUS_COMBO },
  { id: 'landless-belcher', name: 'Landless Belcher', text: LANDLESS_BELCHER },
  { id: 'gruul-valakut', name: 'Gruul Valakut', text: GRUUL_VALAKUT },
  { id: 'burn', name: 'Burn', text: BURN },
  { id: 'grixis-reanimator', name: 'Grixis Reanimator', text: GRIXIS_REANIMATOR },
  { id: 'eldrazi-aggro', name: 'Eldrazi Aggro', text: ELDRAZI_AGGRO },
];
