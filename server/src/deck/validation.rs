use std::collections::HashMap;

use thiserror::Error;

use super::format::Format;
use super::loader::DeckEntry;
use super::modern_banned::MODERN_BANNED;
use crate::cards::card_by_name;
use crate::game::card::Supertype;

/// The deck construction rules of a format.
pub struct DeckRules {
    pub min_main_cards: u32,
    pub max_sideboard_cards: u32,
    pub max_copies: u32,
    pub banned: &'static [&'static str],
}

/// CR 100.2a: 60 or more main deck cards, at most four of a card other than
/// basic lands. CR 100.4a: at most 15 sideboard cards.
const MODERN_RULES: DeckRules = DeckRules {
    min_main_cards: 60,
    max_sideboard_cards: 15,
    max_copies: 4,
    banned: &MODERN_BANNED,
};

impl Format {
    /// The deck rules the server checks for this format. A format without
    /// rules accepts any deck the loader can build.
    pub fn deck_rules(self) -> Option<&'static DeckRules> {
        match self {
            Self::Modern => Some(&MODERN_RULES),
            Self::Standard
            | Self::Legacy
            | Self::Vintage
            | Self::Commander
            | Self::Pioneer
            | Self::Pauper
            | Self::Draft => None,
        }
    }
}

/// A rule of the format that a deck breaks. The message names the card and
/// the rule so a player can fix the deck.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum DeckError {
    #[error("a {format} main deck needs at least {min} cards, and this one has {count}")]
    MainDeckTooSmall {
        format: &'static str,
        min: u32,
        count: u32,
    },
    #[error("a {format} sideboard can have at most {max} cards, and this one has {count}")]
    SideboardTooLarge {
        format: &'static str,
        max: u32,
        count: u32,
    },
    #[error("{card} is banned in {format}")]
    Banned { card: String, format: &'static str },
    #[error("{card} is not a card this server can play")]
    UnknownCard { card: String },
    #[error(
        "{card}: a {format} deck can have at most {max} copies of a card other than a basic land, counting the sideboard, and this one has {count}"
    )]
    TooManyCopies {
        card: String,
        format: &'static str,
        max: u32,
        count: u32,
    },
}

/// Checks a deck against the rules of `format`. The first broken rule is the
/// error.
pub fn validate_deck(
    format: Format,
    main: &[DeckEntry],
    sideboard: &[DeckEntry],
) -> Result<(), DeckError> {
    let Some(rules) = format.deck_rules() else {
        return Ok(());
    };
    let format = format.display_name();

    let main_count = card_count(main);
    if main_count < rules.min_main_cards {
        return Err(DeckError::MainDeckTooSmall {
            format,
            min: rules.min_main_cards,
            count: main_count,
        });
    }
    let sideboard_count = card_count(sideboard);
    if sideboard_count > rules.max_sideboard_cards {
        return Err(DeckError::SideboardTooLarge {
            format,
            max: rules.max_sideboard_cards,
            count: sideboard_count,
        });
    }

    let all_entries = || main.iter().chain(sideboard);

    if let Some(entry) =
        all_entries().find(|entry| rules.banned.contains(&entry.card_name.as_str()))
    {
        return Err(DeckError::Banned {
            card: entry.card_name.clone(),
            format,
        });
    }

    let mut copies: Vec<(&str, u32)> = Vec::new();
    let mut index_by_name: HashMap<&str, usize> = HashMap::new();
    for entry in all_entries() {
        let name = entry.card_name.as_str();
        let Some(definition) = card_by_name(name) else {
            return Err(DeckError::UnknownCard {
                card: entry.card_name.clone(),
            });
        };
        if definition.supertypes.contains(&Supertype::Basic) {
            continue;
        }
        let index = *index_by_name.entry(name).or_insert_with(|| {
            copies.push((name, 0));
            copies.len() - 1
        });
        copies[index].1 += entry.count;
    }

    match copies
        .into_iter()
        .find(|(_, count)| *count > rules.max_copies)
    {
        Some((card, count)) => Err(DeckError::TooManyCopies {
            card: card.to_string(),
            format,
            max: rules.max_copies,
            count,
        }),
        None => Ok(()),
    }
}

fn card_count(entries: &[DeckEntry]) -> u32 {
    entries
        .iter()
        .map(|entry| entry.count)
        .fold(0, u32::saturating_add)
}
