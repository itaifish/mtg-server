use std::collections::BTreeMap;
use std::fmt;

use super::matchup::{Deck, SEATS};
use super::runner::{GameReport, Outcome};

const PERCENT: f64 = 100.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DeckTally {
    pub(crate) games: u32,
    pub(crate) wins: u32,
    pub(crate) mulligans: u32,
    pub(crate) kept_seven: u32,
}

#[derive(Debug, Default)]
pub(crate) struct DeckStats(BTreeMap<Deck, DeckTally>);

impl DeckStats {
    pub(crate) fn add(&mut self, report: &GameReport) {
        let decks = [report.matchup.first, report.matchup.second];
        for ((seat, deck), mulligans) in SEATS.iter().zip(decks).zip(report.mulligans) {
            let tally = self.0.entry(deck).or_default();
            tally.games += 1;
            tally.mulligans += mulligans;
            tally.kept_seven += u32::from(mulligans == 0);
            tally.wins += u32::from(
                matches!(&report.outcome, Outcome::Won { seat: winner } if winner == seat),
            );
        }
    }

    #[cfg(test)]
    pub(crate) fn of(&self, deck: Deck) -> DeckTally {
        self.0.get(&deck).copied().unwrap_or_default()
    }
}

fn percent(count: u32, games: u32) -> f64 {
    if games == 0 {
        return 0.0;
    }
    PERCENT * f64::from(count) / f64::from(games)
}

impl fmt::Display for DeckStats {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (deck, tally) in &self.0 {
            writeln!(
                out,
                "  deck {}: {} seats, won {:.1}%, kept seven {:.1}%, {:.2} mulligans a game",
                deck.name(),
                tally.games,
                percent(tally.wins, tally.games),
                percent(tally.kept_seven, tally.games),
                f64::from(tally.mulligans) / f64::from(tally.games.max(1)),
            )?;
        }
        Ok(())
    }
}
