use std::sync::LazyLock;

use super::env;
use super::matchup::{Deck, Matchup, MATCHUPS};
use super::runner::{play, play_traced, GameReport, Limits, TURN_CAP};
use super::style::Style;
use super::trace::Trace;

const SEED: u64 = 11;

/// The traced game that the tests below share, played once.
static TRACED: LazyLock<(Trace, GameReport)> = LazyLock::new(|| {
    let mut trace = Trace::default();
    let report = play_traced(
        MATCHUPS[0],
        SEED,
        Style::Classic,
        Limits::default(),
        Some(&mut trace),
    );
    (trace, report)
});

#[test]
fn a_trace_does_not_change_the_game() {
    let (_, traced) = &*TRACED;
    let plain = play(MATCHUPS[0], SEED, Style::Classic, None);

    assert_eq!(traced.outcome, plain.outcome);
    assert_eq!(traced.steps, plain.steps);
    assert_eq!(traced.trail, plain.trail);
}

#[test]
fn a_trace_has_every_turn_once_with_both_seats() {
    let (trace, report) = &*TRACED;

    let turns: Vec<u32> = trace.turns.iter().map(|turn| turn.turn).collect();
    let last = turns.last().copied().unwrap_or(0);
    assert_eq!(turns, (1..=last).collect::<Vec<u32>>());
    assert!(last >= report.turns.saturating_sub(1));
    assert!(trace.turns.iter().all(|turn| turn.seats.len() == 2));
    assert!(trace.turns.iter().any(|turn| !turn.actions.is_empty()));
}

#[test]
fn every_deck_has_a_name() {
    for &matchup in MATCHUPS.iter() {
        let name = matchup.first.name();
        assert_eq!(Deck::named(name), Some(matchup.first));
    }
    assert_eq!(Deck::named("no such deck"), None);
}

/// Run with `MTG_SOAK_FIRST_DECK=control MTG_SOAK_SECOND_DECK=affinity
/// MTG_SOAK_FIRST_SEED=7 cargo test --release -- --ignored soak_trace
/// --nocapture`.
#[test]
#[ignore = "prints one game turn by turn"]
fn soak_trace_one_game() {
    let matchup = Matchup {
        first: env::deck_or(env::FIRST_DECK, Deck::AzoriusControl),
        second: env::deck_or(env::SECOND_DECK, Deck::AzoriusControl),
    };
    let seed = env::number_or(env::FIRST_SEED, SEED);
    let limits = Limits {
        turns: env::number_or(env::TURN_CAP, TURN_CAP),
        ..Default::default()
    };
    let mut trace = Trace::default();
    let style = env::styles().of_seed(seed);
    let report = play_traced(matchup, seed, style, limits, Some(&mut trace));
    println!("{trace}");
    println!(
        "{matchup:?} seed {seed} style {style:?}: {:?} ({:?}) after {} turns and {} steps",
        report.outcome, report.end, report.turns, report.steps
    );
}
