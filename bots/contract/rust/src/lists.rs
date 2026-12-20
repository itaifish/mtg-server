//! The agent's decklist and what the observation says about it, and the
//! cards the opponent has revealed. `encoder.md` defines the deck tokens
//! these become.

use std::collections::BTreeMap;

use crate::constants::LIST_MAX_TOKENS;
use crate::error::ContractError;
use crate::ids::CardId;
use crate::vocab::{Section, Vocabulary};

/// One seat's decklist as card counts per section. Entries are merged and
/// kept in card id order, so the same multiset gives the same list whatever
/// order it was printed in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckList {
    main: BTreeMap<CardId, u16>,
    sideboard: BTreeMap<CardId, u16>,
}

fn merged(
    section: Section,
    entries: impl IntoIterator<Item = (CardId, u16)>,
) -> Result<BTreeMap<CardId, u16>, ContractError> {
    let mut counts: BTreeMap<CardId, u16> = BTreeMap::new();
    for (card, count) in entries {
        if count == 0 || card == CardId::PAD || card == CardId::UNKNOWN {
            return Err(ContractError::BadListEntry {
                section: section.name(),
                card: card.0,
                count,
            });
        }
        let total = counts.entry(card).or_default();
        *total = total
            .checked_add(count)
            .ok_or(ContractError::BadListEntry {
                section: section.name(),
                card: card.0,
                count,
            })?;
    }
    Ok(counts)
}

impl DeckList {
    /// Builds a list and checks that its distinct entries, main deck and
    /// sideboard counted apart, fit the `LIST_MAX_TOKENS` deck tokens the
    /// observation reserves for them. The environment calls this before a
    /// game starts, so a list that is too wide never reaches the encoder.
    pub fn new(
        main: impl IntoIterator<Item = (CardId, u16)>,
        sideboard: impl IntoIterator<Item = (CardId, u16)>,
    ) -> Result<Self, ContractError> {
        let list = Self {
            main: merged(Section::Main, main)?,
            sideboard: merged(Section::Sideboard, sideboard)?,
        };
        let entries = list.main.len() + list.sideboard.len();
        if entries > LIST_MAX_TOKENS {
            return Err(ContractError::ListTooWide {
                entries,
                max: LIST_MAX_TOKENS,
            });
        }
        Ok(list)
    }

    fn section(&self, section: Section) -> &BTreeMap<CardId, u16> {
        match section {
            Section::Main => &self.main,
            Section::Sideboard => &self.sideboard,
        }
    }

    pub fn count(&self, section: Section, card: CardId) -> u16 {
        self.section(section)
            .get(&card)
            .copied()
            .unwrap_or_default()
    }

    /// Every entry, the main deck then the sideboard, each in card id order.
    pub fn entries(&self) -> impl Iterator<Item = (Section, CardId, u16)> + '_ {
        [Section::Main, Section::Sideboard]
            .into_iter()
            .flat_map(move |section| {
                self.section(section)
                    .iter()
                    .map(move |(card, count)| (section, *card, *count))
            })
    }
}

/// The copies of a list entry the agent cannot point at yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remaining {
    /// Main deck copies the agent cannot see now: in the library, or in any
    /// other zone the agent cannot look at.
    UnseenMain(u16),
    /// Sideboard copies still in the sideboard.
    AvailableSideboard(u16),
}

impl Remaining {
    pub fn section(self) -> Section {
        match self {
            Self::UnseenMain(_) => Section::Main,
            Self::AvailableSideboard(_) => Section::Sideboard,
        }
    }
}

/// One deck token of the agent's list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeckEntry {
    pub card: CardId,
    pub list_count: u16,
    pub remaining: Remaining,
}

/// One seat's list as the copies the game made from it: each copy under the
/// key the environment knows it by, with the card it was printed as and the
/// section it started the game in. The list is built from the copies, so a
/// tally can never count more copies than the list holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListCopies<K> {
    list: DeckList,
    copies: BTreeMap<K, (Section, CardId)>,
}

impl<K: Ord> ListCopies<K> {
    /// Fails like `DeckList::new`, and when two copies share a key.
    pub fn new(
        copies: impl IntoIterator<Item = (K, Section, CardId)>,
    ) -> Result<Self, ContractError> {
        let mut keyed: BTreeMap<K, (Section, CardId)> = BTreeMap::new();
        for (key, section, card) in copies {
            if keyed.insert(key, (section, card)).is_some() {
                return Err(ContractError::DuplicateListCopy);
            }
        }
        let entries = |wanted: Section| {
            let mut counts: BTreeMap<CardId, u16> = BTreeMap::new();
            for (section, card) in keyed.values() {
                if *section == wanted {
                    let count = counts.entry(*card).or_default();
                    *count = count.saturating_add(1);
                }
            }
            counts
        };
        let list = DeckList::new(entries(Section::Main), entries(Section::Sideboard))?;
        Ok(Self {
            list,
            copies: keyed,
        })
    }

    pub fn list(&self) -> &DeckList {
        &self.list
    }

    /// Each copy's key, starting section and printed card, in key order.
    pub fn copies(&self) -> impl Iterator<Item = (&K, Section, CardId)> + '_ {
        self.copies
            .iter()
            .map(|(key, (section, card))| (key, *section, *card))
    }

    /// The agent's deck tokens. `accounted` says whether the agent can point
    /// at one copy where it is now: a main deck copy once the agent sees it
    /// outside the library, a sideboard copy once it has left the sideboard.
    /// Each copy counts against the section it started the game in, so a
    /// wished sideboard copy never changes the main deck's count of the same
    /// card.
    pub fn tally(&self, mut accounted: impl FnMut(&K, Section) -> bool) -> OwnList {
        let mut seen: BTreeMap<(Section, CardId), u16> = BTreeMap::new();
        for (key, (section, card)) in &self.copies {
            if accounted(key, *section) {
                *seen.entry((*section, *card)).or_default() += 1;
            }
        }
        let entries = self
            .list
            .entries()
            .map(|(section, card, list_count)| {
                let left = list_count - seen.get(&(section, card)).copied().unwrap_or_default();
                DeckEntry {
                    card,
                    list_count,
                    remaining: match section {
                        Section::Main => Remaining::UnseenMain(left),
                        Section::Sideboard => Remaining::AvailableSideboard(left),
                    },
                }
            })
            .collect();
        OwnList { entries }
    }
}

/// The agent's deck tokens: one per list entry, main deck then sideboard,
/// each in card id order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnList {
    entries: Vec<DeckEntry>,
}

impl OwnList {
    pub fn entries(&self) -> &[DeckEntry] {
        &self.entries
    }
}

/// The opponent's revealed cards: for each card, the most copies the agent
/// has seen at one time during the game. That is a lower bound on the copies
/// in the opponent's list, and it never counts a card twice when the card
/// was hidden and seen again.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RevealedCards {
    copies: BTreeMap<CardId, u16>,
}

impl RevealedCards {
    /// Raises each card's count to the copies in `visible`, the opponent's
    /// nontoken cards the agent can name right now. `<unknown>` cards are
    /// skipped.
    pub fn observe(&mut self, visible: impl IntoIterator<Item = CardId>) {
        let mut now: BTreeMap<CardId, u16> = BTreeMap::new();
        for card in visible
            .into_iter()
            .filter(|card| *card != CardId::UNKNOWN && *card != CardId::PAD)
        {
            *now.entry(card).or_default() += 1;
        }
        for (card, count) in now {
            let most = self.copies.entry(card).or_default();
            *most = (*most).max(count);
        }
    }

    /// Each revealed card with its copies, in card id order.
    pub fn entries(&self) -> impl Iterator<Item = (CardId, u16)> + '_ {
        self.copies.iter().map(|(card, copies)| (*card, *copies))
    }

    pub fn len(&self) -> usize {
        self.copies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.copies.is_empty()
    }
}
