//! The Experiment 1 decklists and the few card facts the synthetic games
//! need. The lists copy `frontend/src/utils/presetDecks.json` for
//! `ruby-storm` and `esper-goryos`.

use std::collections::{BTreeMap, HashMap};

use mtg_bots_contract::ids::{CardId, DeckId, Tables, CREATURE_TYPE_PREFIX, TOKEN_PREFIX};
use mtg_bots_contract::posterior::ManifestList;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SyntheticDeck {
    RubyStorm,
    EsperGoryos,
}

impl SyntheticDeck {
    pub const ALL: [Self; 2] = [Self::RubyStorm, Self::EsperGoryos];

    fn list(self) -> &'static DeckList {
        DECK_LISTS
            .iter()
            .find(|list| list.deck == self)
            .expect("DECK_LISTS has every SyntheticDeck")
    }

    pub fn slug(self) -> &'static str {
        self.list().slug
    }
}

struct DeckList {
    deck: SyntheticDeck,
    slug: &'static str,
    main: &'static [(&'static str, u32)],
    sideboard: &'static [(&'static str, u32)],
}

const DECK_LISTS: [DeckList; 2] = [
    DeckList {
        deck: SyntheticDeck::RubyStorm,
        slug: "ruby-storm",
        main: &[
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
        ],
        sideboard: &[
            ("Past in Flames", 1),
            ("Grapeshot", 1),
            ("Empty the Warrens", 1),
            ("Prismatic Ending", 4),
            ("Wear // Tear", 3),
            ("Thoughtseize", 4),
            ("Brotherhood's End", 1),
        ],
    },
    DeckList {
        deck: SyntheticDeck::EsperGoryos,
        slug: "esper-goryos",
        main: &[
            ("Atraxa, Grand Unifier", 4),
            ("Breeding Pool", 1),
            ("Ephemerate", 4),
            ("Faithful Mending", 3),
            ("Flooded Strand", 4),
            ("Force of Negation", 2),
            ("Godless Shrine", 1),
            ("Goryo's Vengeance", 4),
            ("Griselbrand", 1),
            ("Hallowed Fountain", 1),
            ("Island", 1),
            ("March of Otherworldly Light", 1),
            ("Marsh Flats", 4),
            ("Meticulous Archive", 1),
            ("Plains", 1),
            ("Polluted Delta", 4),
            ("Prismatic Ending", 2),
            ("Psychic Frog", 4),
            ("Quantum Riddler", 4),
            ("Shadowy Backstreet", 1),
            ("Solitude", 4),
            ("Swamp", 1),
            ("Teferi, Time Raveler", 1),
            ("Thoughtseize", 3),
            ("Undercity Sewers", 1),
            ("Watery Grave", 1),
            ("Wrath of the Skies", 1),
        ],
        sideboard: &[
            ("Celestial Purge", 1),
            ("Consign to Memory", 4),
            ("High Noon", 1),
            ("Mystical Dispute", 3),
            ("Nihil Spellbomb", 2),
            ("Spell Snare", 1),
            ("Teferi, Time Raveler", 1),
            ("Wrath of the Skies", 2),
        ],
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardKind {
    Land,
    Creature {
        power: i32,
        toughness: i32,
    },
    Planeswalker {
        loyalty: u16,
    },
    /// An artifact or enchantment that is not a creature.
    Permanent,
    /// An instant or sorcery, which goes to the graveyard as it resolves.
    Spell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardTraits {
    pub kind: CardKind,
    pub mana_value: u32,
    /// Activated abilities printed on the card, mana abilities excluded.
    pub abilities: u16,
}

const fn land(abilities: u16) -> CardTraits {
    CardTraits {
        kind: CardKind::Land,
        mana_value: 0,
        abilities,
    }
}

const fn spell(mana_value: u32) -> CardTraits {
    CardTraits {
        kind: CardKind::Spell,
        mana_value,
        abilities: 0,
    }
}

const fn permanent(mana_value: u32, abilities: u16) -> CardTraits {
    CardTraits {
        kind: CardKind::Permanent,
        mana_value,
        abilities,
    }
}

const fn creature(power: i32, toughness: i32, mana_value: u32, abilities: u16) -> CardTraits {
    CardTraits {
        kind: CardKind::Creature { power, toughness },
        mana_value,
        abilities,
    }
}

const FETCH: CardTraits = land(1);
const LAND: CardTraits = land(0);

/// The traits of every card in either list, keyed by name. Fetch lands
/// carry their one sacrifice ability.
const TRAITS: &[(&str, CardTraits)] = &[
    ("Scalding Tarn", FETCH),
    ("Bloodstained Mire", FETCH),
    ("Arid Mesa", FETCH),
    ("Wooded Foothills", FETCH),
    ("Flooded Strand", FETCH),
    ("Marsh Flats", FETCH),
    ("Polluted Delta", FETCH),
    ("Blood Crypt", LAND),
    ("Elegant Parlor", LAND),
    ("Raucous Theater", LAND),
    ("Sacred Foundry", LAND),
    ("Mountain", LAND),
    ("Breeding Pool", LAND),
    ("Godless Shrine", LAND),
    ("Hallowed Fountain", LAND),
    ("Island", LAND),
    ("Meticulous Archive", LAND),
    ("Plains", LAND),
    ("Shadowy Backstreet", LAND),
    ("Swamp", LAND),
    ("Undercity Sewers", LAND),
    ("Watery Grave", LAND),
    ("Artist's Talent", permanent(2, 1)),
    ("Ruby Medallion", permanent(2, 0)),
    ("High Noon", permanent(2, 1)),
    ("Nihil Spellbomb", permanent(1, 2)),
    ("Ral, Monsoon Mage", creature(1, 3, 2, 0)),
    ("Atraxa, Grand Unifier", creature(7, 7, 7, 0)),
    ("Griselbrand", creature(7, 7, 8, 1)),
    ("Psychic Frog", creature(1, 2, 3, 2)),
    ("Quantum Riddler", creature(4, 6, 5, 0)),
    ("Solitude", creature(3, 2, 5, 0)),
    (
        "Teferi, Time Raveler",
        CardTraits {
            kind: CardKind::Planeswalker { loyalty: 4 },
            mana_value: 3,
            abilities: 2,
        },
    ),
    ("Hex Magic", spell(2)),
    ("Past in Flames", spell(4)),
    ("Pyretic Ritual", spell(2)),
    ("Manamorphose", spell(2)),
    ("Reckless Impulse", spell(2)),
    ("Desperate Ritual", spell(2)),
    ("Twinned Vision", spell(2)),
    ("Valakut Awakening", spell(3)),
    ("Wish", spell(3)),
    ("Wrenn's Resolve", spell(2)),
    ("Grapeshot", spell(2)),
    ("Empty the Warrens", spell(4)),
    ("Prismatic Ending", spell(1)),
    ("Wear // Tear", spell(3)),
    ("Thoughtseize", spell(1)),
    ("Brotherhood's End", spell(3)),
    ("Ephemerate", spell(1)),
    ("Faithful Mending", spell(2)),
    ("Force of Negation", spell(3)),
    ("Goryo's Vengeance", spell(2)),
    ("March of Otherworldly Light", spell(1)),
    ("Wrath of the Skies", spell(2)),
    ("Celestial Purge", spell(2)),
    ("Consign to Memory", spell(1)),
    ("Mystical Dispute", spell(3)),
    ("Spell Snare", spell(1)),
];

/// The names the scenarios look up, and the token the storm line makes.
pub(crate) struct KeyCards {
    pub grapeshot: &'static str,
    pub empty_the_warrens: &'static str,
    pub griselbrand: &'static str,
    pub goblin_token: &'static str,
}

pub(crate) const KEY_CARDS: KeyCards = KeyCards {
    grapeshot: "Grapeshot",
    empty_the_warrens: "Empty the Warrens",
    griselbrand: "Griselbrand",
    goblin_token: "Goblin",
};

const GOBLIN_TRAITS: CardTraits = creature(1, 1, 0, 0);

/// Every opponent list the manifest names gets the same prior weight.
const MANIFEST_PRIOR: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct ResolvedDeck {
    pub deck: SyntheticDeck,
    pub id: DeckId,
    /// One entry per physical card of the main deck.
    pub main: Vec<CardId>,
    pub manifest: ManifestList,
}

/// The decks and card traits resolved against the embedded card table.
#[derive(Debug, Clone)]
pub struct CardBook {
    traits: HashMap<CardId, CardTraits>,
    decks: BTreeMap<SyntheticDeck, ResolvedDeck>,
    pub grapeshot: CardId,
    pub empty_the_warrens: CardId,
    pub griselbrand: CardId,
    pub goblin_token: CardId,
    /// Every printed card row, for `name_card` candidates.
    pub printed: Vec<CardId>,
    /// Every creature type row, for `creature_type` candidates.
    pub creature_types: Vec<CardId>,
}

fn card(tables: &Tables, name: &str) -> CardId {
    tables
        .cards
        .id(name)
        .unwrap_or_else(|| panic!("card_ids.csv has no row for {name:?}"))
}

fn resolve(tables: &Tables, list: &DeckList) -> ResolvedDeck {
    let main: Vec<CardId> = list
        .main
        .iter()
        .flat_map(|(name, count)| (0..*count).map(move |_| card(tables, name)))
        .collect();
    let mut cards = BTreeMap::new();
    for (name, count) in list.main.iter().chain(list.sideboard) {
        *cards.entry(card(tables, name)).or_insert(0) += count;
    }
    let id = tables
        .decks
        .latest(list.slug)
        .unwrap_or_else(|| panic!("deck_ids.csv has no row for {:?}", list.slug));
    ResolvedDeck {
        deck: list.deck,
        id,
        main,
        manifest: ManifestList {
            deck: id,
            prior: MANIFEST_PRIOR,
            cards,
        },
    }
}

impl CardBook {
    pub fn embedded() -> Self {
        let tables = Tables::embedded();
        let mut traits: HashMap<CardId, CardTraits> = TRAITS
            .iter()
            .map(|(name, traits)| (card(tables, name), *traits))
            .collect();
        let goblin_token = tables
            .cards
            .token(KEY_CARDS.goblin_token)
            .expect("card_ids.csv has the Goblin token row");
        traits.insert(goblin_token, GOBLIN_TRAITS);
        let decks = DECK_LISTS
            .iter()
            .map(|list| (list.deck, resolve(tables, list)))
            .collect();
        let rows =
            (0..tables.cards.table().len()).filter_map(|row| u32::try_from(row).ok().map(CardId));
        let (mut printed, mut creature_types) = (Vec::new(), Vec::new());
        for id in rows {
            let name = tables.cards.name(id).unwrap_or_default();
            let reserved = id == CardId::PAD || id == CardId::UNKNOWN;
            if reserved || name.starts_with(TOKEN_PREFIX) {
                continue;
            }
            if name.starts_with(CREATURE_TYPE_PREFIX) {
                creature_types.push(id);
            } else {
                printed.push(id);
            }
        }
        Self {
            traits,
            decks,
            grapeshot: card(tables, KEY_CARDS.grapeshot),
            empty_the_warrens: card(tables, KEY_CARDS.empty_the_warrens),
            griselbrand: card(tables, KEY_CARDS.griselbrand),
            goblin_token,
            printed,
            creature_types,
        }
    }

    pub fn traits(&self, card: CardId) -> CardTraits {
        *self
            .traits
            .get(&card)
            .unwrap_or_else(|| panic!("no synthetic traits for card {}", card.0))
    }

    pub fn deck(&self, deck: SyntheticDeck) -> &ResolvedDeck {
        &self.decks[&deck]
    }

    pub fn manifest(&self) -> Vec<ManifestList> {
        self.decks
            .values()
            .map(|deck| deck.manifest.clone())
            .collect()
    }
}
