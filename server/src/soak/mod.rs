//! A seeded bot plays Boros Energy and Eldrazi Tron games through the real
//! action functions and checks the game state after every action.

mod bot;
mod combat;
mod decisions;
mod failure;
mod invariants;
mod mana;
mod matchup;
mod pregame;
mod runner;
mod summary;

mod tests_bot;
mod tests_invariants;
mod tests_regressions;
mod tests_soak;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use matchup::{Matchup, MATCHUPS};
use runner::{play, GameReport};
use summary::Summary;

/// Plays `seeds_per_matchup` games of every matchup, seeds starting at
/// `first_seed`, spread over the machine's cores.
pub(crate) fn soak(first_seed: u64, seeds_per_matchup: u64) -> (Summary, Vec<GameReport>) {
    let games: Vec<(Matchup, u64)> = MATCHUPS
        .iter()
        .flat_map(|matchup| {
            (first_seed..first_seed + seeds_per_matchup).map(move |seed| (*matchup, seed))
        })
        .collect();
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    let mut reports: Vec<GameReport> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut played = vec![];
                    while let Some((matchup, seed)) =
                        games.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        played.push(play(*matchup, *seed, None));
                    }
                    played
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a soak worker panicked"))
            .collect()
    });
    reports.sort_by_key(|report| (report.matchup, report.seed));
    let mut summary = Summary::default();
    for report in &reports {
        summary.add(report);
    }
    (summary, reports)
}
