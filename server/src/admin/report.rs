use std::io::{self, Write};

use super::args::LIMIT_FLAG;
use super::check::Failure;

/// The result of a replay-check run.
#[derive(Debug, Default)]
pub struct Report {
    checked: usize,
    failures: Vec<(String, Failure)>,
    not_checked: i64,
}

impl Report {
    pub fn record(&mut self, game_id: &str, result: Result<(), Failure>) {
        self.checked += 1;
        if let Err(failure) = result {
            self.failures.push((game_id.to_string(), failure));
        }
    }

    /// Counts started games that matched the filter and that the limit left
    /// out.
    pub fn leave_unchecked(&mut self, games: i64) {
        self.not_checked += games;
    }

    pub fn passed(&self) -> bool {
        self.failures.is_empty()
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
        if self.not_checked > 0 {
            writeln!(
                out,
                "started games not checked: {} (raise {LIMIT_FLAG} to check them)",
                self.not_checked
            )?;
        }
        Ok(())
    }
}
