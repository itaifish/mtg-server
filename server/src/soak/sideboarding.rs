use std::mem;
use std::ops::RangeInclusive;

use rand::seq::index::sample;
use rand::Rng;

use crate::cards::card_by_name;
use crate::deck::loader::DeckEntry;
use crate::game::card::CardType;

/// How many sideboard cards a sideboarded seat brings in.
const SWAPS: RangeInclusive<usize> = 3..=8;
const ONE_COPY: u32 = 1;

type DeckList<'a> = &'a [(&'a str, u32)];

fn copies<'a>(list: DeckList<'a>) -> Vec<&'a str> {
    list.iter()
        .flat_map(|(name, count)| (0..*count).map(move |_| *name))
        .collect()
}

fn is_land(name: &str) -> bool {
    card_by_name(name).is_some_and(|card| card.card_types.contains(&CardType::Land))
}

fn entries(names: &[&str]) -> Vec<DeckEntry> {
    let mut entries: Vec<DeckEntry> = vec![];
    for name in names {
        match entries.iter_mut().find(|entry| entry.card_name == *name) {
            Some(entry) => entry.count += ONE_COPY,
            None => entries.push(DeckEntry {
                card_name: (*name).into(),
                count: ONE_COPY,
            }),
        }
    }
    entries
}

/// The deck and sideboard after a seeded swap of sideboard cards for
/// nonland cards of the deck, as a player does between the games of a
/// match. Both keep their size.
pub(crate) fn sideboarded(
    rng: &mut impl Rng,
    main: DeckList,
    sideboard: DeckList,
) -> (Vec<DeckEntry>, Vec<DeckEntry>) {
    let mut main = copies(main);
    let mut sideboard = copies(sideboard);
    let nonlands: Vec<usize> = (0..main.len())
        .filter(|index| !is_land(main[*index]))
        .collect();
    let swaps = rng
        .gen_range(SWAPS)
        .min(sideboard.len())
        .min(nonlands.len());
    let going_out = sample(rng, nonlands.len(), swaps);
    let coming_in = sample(rng, sideboard.len(), swaps);
    for (out, into) in going_out.iter().zip(coming_in.iter()) {
        mem::swap(&mut main[nonlands[out]], &mut sideboard[into]);
    }
    (entries(&main), entries(&sideboard))
}
