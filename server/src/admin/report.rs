use std::io::{self, Write};

use super::args::LIMIT_FLAG;
use super::check::Failure;

/// The result of a replay-check run.
#[derive(Debug, Default)]
pub struct Report {
    checked: usize,
    failures: Vec<(String, Failure)>,
    skipped: i64,
    not_checked: i64,
    not_reached: usize,
}

impl Report {
    pub fn record(&mut self, game_id: &str, result: Result<(), Failure>) {
        self.checked += 1;
        if let Err(failure) = result {
            self.failures.push((game_id.to_string(), failure));
        }
    }

    /// Counts started games that another build started or saved last. This
    /// build cannot compare them, and they are not mismatches.
    pub fn skip(&mut self, games: i64) {
        self.skipped += games;
    }

    /// Counts started games that matched the filter and that the limit left
    /// out.
    pub fn leave_unchecked(&mut self, games: i64) {
        self.not_checked += games;
    }

    /// Counts listed games that an error kept the run from reading.
    pub fn stop_before(&mut self, games: usize) {
        self.not_reached += games;
    }

    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }

    /// Whether the run compared no game and skipped at least one, so it
    /// says nothing about the database.
    pub fn only_skipped(&self) -> bool {
        self.checked == 0 && self.skipped > 0
    }

    /// Whether the run looked at no game, so there is nothing to print
    /// before an error.
    pub fn is_empty(&self) -> bool {
        self.checked == 0 && self.skipped == 0
    }

    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        for (game_id, failure) in &self.failures {
            writeln!(out, "MISMATCH {game_id}: {failure}")?;
        }
        writeln!(
            out,
            "games checked: {}, matching: {}, mismatches: {}",
            self.checked,
            self.checked - self.failures.len(),
            self.failures.len()
        )?;
        if self.skipped > 0 {
            writeln!(
                out,
                "skipped (started or saved by another build): {}",
                self.skipped
            )?;
        }
        if self.not_checked > 0 {
            writeln!(
                out,
                "started games not checked: {} (raise {LIMIT_FLAG} to check them)",
                self.not_checked
            )?;
        }
        if self.not_reached > 0 {
            writeln!(
                out,
                "listed games not reached before the error: {}",
                self.not_reached
            )?;
        }
        Ok(())
    }
}
