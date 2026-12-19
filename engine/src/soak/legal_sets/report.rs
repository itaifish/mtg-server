use std::collections::BTreeMap;
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};

use crate::game::state::GameState;

use super::super::matchup::Matchup;
use super::super::runner::{play_observed, GameReport, Limits};
use super::super::spread;
use super::super::style::{Style, Styles};
use super::{check_state, Disagreement, Mismatch, Tally};

const CHECKING: &str = "checking the legal sets";
const NO_MESSAGE: &str = "a panic with no message";

/// A disagreement and the game it showed in. The seed, the style and the
/// step replay the game up to it.
#[derive(Debug, Clone)]
pub(crate) struct Finding {
    pub(crate) matchup: Matchup,
    pub(crate) seed: u64,
    pub(crate) style: Style,
    pub(crate) step: u32,
    pub(crate) turn: u32,
    pub(crate) disagreement: Disagreement,
}

/// One game with its lists checked.
pub(crate) struct Checked {
    pub(crate) report: GameReport,
    pub(crate) tally: Tally,
    pub(crate) findings: Vec<Finding>,
}

fn panic_disagreement(payload: &(dyn std::any::Any + Send)) -> Disagreement {
    let message = payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(ToString::to_string))
        .unwrap_or_else(|| NO_MESSAGE.to_string());
    Disagreement {
        mismatch: Mismatch::Panic,
        action: CHECKING.to_string(),
        subject: String::new(),
        answer: message,
    }
}

/// Plays one game as the soak does and checks the lists before one step
/// in `period`. The seed moves the steps, so the games of a soak check
/// different steps of a turn.
pub(crate) fn play_checked(matchup: Matchup, seed: u64, style: Style, period: u32) -> Checked {
    let period = u64::from(period.max(1));
    let mut tally = Tally::default();
    let mut findings = vec![];
    let mut observe = |state: &GameState, step: u32| {
        if !(u64::from(step) + seed).is_multiple_of(period) {
            return;
        }
        let found = catch_unwind(AssertUnwindSafe(|| check_state(state, &mut tally)))
            .unwrap_or_else(|payload| vec![panic_disagreement(&*payload)]);
        findings.extend(found.into_iter().map(|disagreement| Finding {
            matchup,
            seed,
            style,
            step,
            turn: state.turn_number,
            disagreement,
        }));
    };
    let report = play_observed(matchup, seed, style, Limits::default(), None, &mut observe);
    Checked {
        report,
        tally,
        findings,
    }
}

/// The totals of a soak with the lists checked.
#[derive(Debug, Default)]
pub(crate) struct LegalSetsReport {
    games: u32,
    pub(crate) tally: Tally,
    pub(crate) findings: Vec<Finding>,
    /// The games the soak failed for another reason.
    failures: Vec<String>,
}

impl LegalSetsReport {
    fn add(&mut self, checked: Checked) {
        self.games += 1;
        self.tally += checked.tally;
        self.findings.extend(checked.findings);
        if let Some(failure) = checked.report.failure() {
            self.failures.push(format!(
                "{} seed {} {:?} step {}: {failure}",
                name(checked.report.matchup),
                checked.report.seed,
                checked.report.style,
                checked.report.steps
            ));
        }
    }

    pub(crate) fn failure_count(&self) -> usize {
        self.failures.len()
    }
}

const PERCENT: f64 = 100.0;

fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        return 0.0;
    }
    part as f64 / whole as f64 * PERCENT
}

fn name(matchup: Matchup) -> String {
    format!("{} vs {}", matchup.first.name(), matchup.second.name())
}

impl fmt::Display for LegalSetsReport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tally = &self.tally;
        writeln!(
            formatter,
            "legal sets: {} games, {} states, {} casts, {} bestow casts, {} abilities, \
             {} declarations",
            self.games,
            tally.states,
            tally.casts,
            tally.bestow_casts,
            tally.abilities,
            tally.declarations
        )?;
        writeln!(
            formatter,
            "targets: {} listed, {} unlisted, {} paid from a filled pool, {} unpaid, {} unsettled, \
             {} unlisted unsettled ({:.2}% of unlisted)",
            tally.listed_targets,
            tally.unlisted_targets,
            tally.filled_pools,
            tally.unpaid,
            tally.unsettled,
            tally.unsettled_unlisted,
            percent(tally.unsettled_unlisted, tally.unlisted_targets)
        )?;
        writeln!(formatter, "target counts: {} actions", tally.target_counts)?;
        writeln!(
            formatter,
            "unlisted spells with targets: {} ways tried",
            tally.unlisted_spells
        )?;
        writeln!(
            formatter,
            "choices: {} decisions, {} listed, {} unlisted, {} unsettled",
            tally.choice_decisions,
            tally.listed_choices,
            tally.unlisted_choices,
            tally.unsettled_choices
        )?;
        writeln!(
            formatter,
            "attackers: {} listed, {} unlisted, {} attack targets",
            tally.listed_attackers, tally.unlisted_attackers, tally.attack_targets
        )?;
        writeln!(
            formatter,
            "blockers: {} declarations, {} blocks",
            tally.block_declarations, tally.blocks
        )?;
        let mut groups: BTreeMap<&Disagreement, (u32, &Finding)> = BTreeMap::new();
        for finding in &self.findings {
            groups
                .entry(&finding.disagreement)
                .or_insert((0, finding))
                .0 += 1;
        }
        writeln!(
            formatter,
            "disagreements: {} in {} kinds",
            self.findings.len(),
            groups.len()
        )?;
        for (disagreement, (count, first)) in groups {
            writeln!(
                formatter,
                "DISAGREEMENT x{count} {:?}: {} at {}: {} (first in {} seed {} {:?} step {} turn {})",
                disagreement.mismatch,
                disagreement.action,
                disagreement.subject,
                disagreement.answer,
                name(first.matchup),
                first.seed,
                first.style,
                first.step,
                first.turn
            )?;
        }
        for failure in &self.failures {
            writeln!(formatter, "FAILED {failure}")?;
        }
        Ok(())
    }
}

/// Plays `seeds_per_matchup` games of each of `matchups`, seeds starting
/// at `first_seed`, and checks the lists before one step in `period`.
pub(crate) fn soak_legal_sets(
    matchups: &[Matchup],
    first_seed: u64,
    seeds_per_matchup: u64,
    styles: Styles,
    period: u32,
) -> LegalSetsReport {
    let games: Vec<(Matchup, u64)> = matchups
        .iter()
        .flat_map(|matchup| {
            (first_seed..first_seed + seeds_per_matchup).map(move |seed| (*matchup, seed))
        })
        .collect();
    let mut checked = spread(&games, |matchup, seed| {
        play_checked(matchup, seed, styles.of_seed(seed), period)
    });
    checked.sort_by_key(|game| (game.report.matchup, game.report.seed));
    let mut report = LegalSetsReport::default();
    for game in checked {
        report.add(game);
    }
    report
}
