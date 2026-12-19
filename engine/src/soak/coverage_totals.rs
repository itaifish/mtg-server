use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::coverage::{Coverage, Line};
use super::guests::GUESTS;
use super::matchup::listed_cards;

const NAME_WIDTH: usize = 30;
const COUNT_WIDTH: usize = 9;

/// How many games of a soak run used a card.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CardGames {
    /// Games in which the card was cast or played as a land.
    pub(crate) played: u32,
    /// Games in which an ability of the card was activated.
    pub(crate) activated: u32,
    /// Games in which either happened.
    pub(crate) used: u32,
    /// Games in which Karn's wish took the card.
    pub(crate) wished: u32,
}

/// How often a soak run played a line.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineGames {
    pub(crate) games: u32,
    pub(crate) times: u32,
}

/// The coverage of a soak run.
#[derive(Debug, Default)]
pub(crate) struct CoverageTotals {
    cards: BTreeMap<String, CardGames>,
    lines: BTreeMap<Line, LineGames>,
}

impl CoverageTotals {
    pub(crate) fn add(&mut self, coverage: &Coverage) {
        let used: BTreeSet<&String> = coverage.played.union(&coverage.activated).collect();
        for card in &coverage.played {
            self.cards.entry(card.clone()).or_default().played += 1;
        }
        for card in &coverage.activated {
            self.cards.entry(card.clone()).or_default().activated += 1;
        }
        for card in used {
            self.cards.entry(card.clone()).or_default().used += 1;
        }
        for card in &coverage.wished {
            self.cards.entry(card.clone()).or_default().wished += 1;
        }
        for (line, times) in &coverage.lines {
            let total = self.lines.entry(*line).or_default();
            total.games += 1;
            total.times += times;
        }
    }

    pub(crate) fn card(&self, name: &str) -> CardGames {
        self.cards.get(name).copied().unwrap_or_default()
    }

    /// The cards of the frozen lists that no game cast, played or activated.
    pub(crate) fn never_used(&self) -> Vec<&'static str> {
        listed_cards()
            .into_iter()
            .filter(|name| self.card(name).used == 0)
            .collect()
    }
}

impl fmt::Display for CoverageTotals {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            out,
            "  games per card: {:NAME_WIDTH$}{:>COUNT_WIDTH$}{:>COUNT_WIDTH$}{:>COUNT_WIDTH$}\
             {:>COUNT_WIDTH$}",
            "", "played", "activated", "either", "wished"
        )?;
        let listed = listed_cards();
        let mut rows: Vec<(&str, CardGames)> = listed
            .iter()
            .chain(GUESTS.iter())
            .map(|name| (*name, self.card(name)))
            .collect();
        rows.sort_by_key(|(name, games)| (games.used, *name));
        for (name, games) in rows {
            writeln!(
                out,
                "    {name:NAME_WIDTH$}{:>COUNT_WIDTH$}{:>COUNT_WIDTH$}{:>COUNT_WIDTH$}\
                 {:>COUNT_WIDTH$}",
                games.played, games.activated, games.used, games.wished
            )?;
        }
        for (line, total) in &self.lines {
            writeln!(
                out,
                "  line {line:?}: {} games, {} times",
                total.games, total.times
            )?;
        }
        writeln!(
            out,
            "  listed cards never used: {:?} of {}",
            self.never_used(),
            listed.len()
        )
    }
}
