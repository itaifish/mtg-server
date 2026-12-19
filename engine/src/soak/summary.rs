use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt;

use super::coverage_totals::CoverageTotals;
use super::deck_stats::DeckStats;
use super::failure::FailureKind;
use super::matchup::{Matchup, FIRST_SEAT};
use super::runner::{EndCause, GameReport, Outcome};
use super::style::Style;

/// Game lengths are grouped into buckets of this many turns.
const TURN_BUCKET: u32 = 5;
/// Failing games listed in the report, so a large soak stays readable.
const LISTED_FAILURES: usize = 40;
const LISTED_ANOMALIES: usize = 15;
/// "Above 5" is the storm count the storm deck reports.
const STORM_COUNT_REPORT_THRESHOLD: u32 = 5;

#[derive(Debug, Default, Clone, Copy)]
struct Results {
    first_seat_wins: u32,
    second_seat_wins: u32,
    draws: u32,
    capped: u32,
    /// The capped games that were stalled at the turn cap and were played
    /// on until a player came closer to losing.
    played_on: u32,
    failures: u32,
    turns: u32,
    /// CR 104.3c: the games a player lost by drawing from an empty library.
    decked: u32,
}

impl Results {
    fn games(&self) -> u32 {
        self.first_seat_wins + self.second_seat_wins + self.draws + self.capped + self.failures
    }

    fn mean_turns(&self) -> f64 {
        f64::from(self.turns) / f64::from(self.games().max(1))
    }
}

/// The totals of a soak run.
#[derive(Debug, Default)]
pub struct Summary {
    games: u32,
    styles: BTreeMap<Style, u32>,
    results: BTreeMap<Matchup, Results>,
    failures: BTreeMap<FailureKind, u32>,
    turn_buckets: BTreeMap<u32, u32>,
    failing: Vec<String>,
    anomalies: BTreeMap<String, u32>,
    storm_counts_over_five: u32,
    pub(crate) decks: DeckStats,
    pub(crate) coverage: CoverageTotals,
}

/// The seeds of the games that went past the turn cap, by matchup, and
/// which of them were stalled there and played on.
#[cfg(test)]
pub(crate) fn print_capped_seeds(reports: &[GameReport]) {
    let mut capped: BTreeMap<Matchup, (Vec<u64>, Vec<u64>)> = BTreeMap::new();
    for report in reports {
        if report.outcome == Outcome::Capped {
            let (seeds, played_on) = capped.entry(report.matchup).or_default();
            seeds.push(report.seed);
            if report.played_on {
                played_on.push(report.seed);
            }
        }
    }
    for (matchup, (seeds, played_on)) in capped {
        println!(
            "CAPPED {} vs {}: {} games, seeds {seeds:?}, played on {played_on:?}",
            matchup.first.name(),
            matchup.second.name(),
            seeds.len()
        );
    }
}

/// CR 104.3c: the seeds of the games a player lost by drawing from an
/// empty library, by matchup.
#[cfg(test)]
pub(crate) fn print_decked_seeds(reports: &[GameReport]) {
    let mut decked: BTreeMap<Matchup, Vec<(u64, Style)>> = BTreeMap::new();
    for report in reports {
        if report.end == Some(EndCause::EmptyLibrary) {
            decked
                .entry(report.matchup)
                .or_default()
                .push((report.seed, report.style));
        }
    }
    for (matchup, seeds) in decked {
        println!(
            "DECKED {} vs {}: {} games, seeds {seeds:?}",
            matchup.first.name(),
            matchup.second.name(),
            seeds.len()
        );
    }
}

/// The games in which the bot saw something odd, with the last actions of
/// each.
#[cfg(test)]
pub(crate) fn print_anomaly_seeds(reports: &[GameReport]) {
    for report in reports.iter().filter(|report| !report.anomalies.is_empty()) {
        println!(
            "ANOMALY SEED {:?} seed {} style {:?} step {} turn {}: {:?}",
            report.matchup, report.seed, report.style, report.steps, report.turns, report.anomalies
        );
        for action in &report.trail {
            println!("  {action:?}");
        }
    }
}

impl Summary {
    pub(crate) fn add(&mut self, report: &GameReport) {
        self.games += 1;
        *self.styles.entry(report.style).or_default() += 1;
        let results = self.results.entry(report.matchup).or_default();
        results.turns += report.turns;
        results.decked += u32::from(report.end == Some(EndCause::EmptyLibrary));
        match &report.outcome {
            Outcome::Won { seat } if seat == FIRST_SEAT => results.first_seat_wins += 1,
            Outcome::Won { .. } => results.second_seat_wins += 1,
            Outcome::Draw => results.draws += 1,
            Outcome::Capped => {
                results.capped += 1;
                results.played_on += u32::from(report.played_on);
            }
            Outcome::Stopped => {}
            Outcome::Failed(failure) => {
                results.failures += 1;
                *self.failures.entry(failure.kind).or_default() += 1;
                self.failing.push(format!(
                    "{:?} seed {} style {:?} step {} turn {}: {failure}\n      last actions: {:?}",
                    report.matchup,
                    report.seed,
                    report.style,
                    report.steps,
                    report.turns,
                    report.trail.iter().rev().take(4).collect::<Vec<_>>()
                ));
            }
        }
        *self
            .turn_buckets
            .entry(report.turns / TURN_BUCKET * TURN_BUCKET)
            .or_default() += 1;
        for anomaly in &report.anomalies {
            *self.anomalies.entry(anomaly.clone()).or_default() += 1;
        }
        if report.max_storm_count > STORM_COUNT_REPORT_THRESHOLD {
            self.storm_counts_over_five += 1;
        }
        self.decks.add(report);
        self.coverage.add(&report.coverage);
    }

    pub(crate) fn failure_count(&self) -> u32 {
        self.failures.values().sum()
    }
}

impl fmt::Display for Summary {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            out,
            "soak: {} games, {} failed",
            self.games,
            self.failure_count()
        )?;
        for (matchup, results) in &self.results {
            writeln!(
                out,
                "  {:?} vs {:?}: first seat {} wins, second seat {} wins, {} draws, {} at the \
                 turn cap ({} of them played on past a stall), {} failures, {:.1} turns a game, \
                 {} decked",
                matchup.first,
                matchup.second,
                results.first_seat_wins,
                results.second_seat_wins,
                results.draws,
                results.capped,
                results.played_on,
                results.failures,
                results.mean_turns(),
                results.decked
            )?;
        }
        write!(out, "{}", self.decks)?;
        writeln!(out, "  games by style: {:?}", self.styles)?;
        writeln!(
            out,
            "  games with a storm count above {}: {}",
            STORM_COUNT_REPORT_THRESHOLD, self.storm_counts_over_five
        )?;
        writeln!(out, "  failures by kind: {:?}", self.failures)?;
        let buckets: Vec<String> = self
            .turn_buckets
            .iter()
            .map(|(start, count)| format!("{start}-{}: {count}", start + TURN_BUCKET - 1))
            .collect();
        writeln!(out, "  game length in turns: {}", buckets.join(", "))?;
        for line in self.failing.iter().take(LISTED_FAILURES) {
            writeln!(out, "  FAIL {line}")?;
        }
        let mut anomalies: Vec<(&String, &u32)> = self.anomalies.iter().collect();
        anomalies.sort_by_key(|(_, count)| Reverse(**count));
        for (anomaly, count) in anomalies.into_iter().take(LISTED_ANOMALIES) {
            writeln!(out, "  anomaly x{count}: {anomaly}")?;
        }
        write!(out, "{}", self.coverage)
    }
}
