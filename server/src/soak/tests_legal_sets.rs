//! Unit tests for the legal-set check, on small games.

use std::sync::LazyLock;
use std::thread;

use super::failure::Failure;
use super::legal_sets::{play_checked, soak_legal_sets, Disagreement, Tally};
use super::matchup::{Deck, Matchup};
use super::style::{Style, Styles};

const FIRST_SEED: u64 = 1;
const SAMPLE_SEEDS: u64 = 4;
const SAMPLE_PERIOD: u32 = 7;

const BOROS_TRON: Matchup = Matchup {
    first: Deck::BorosEnergy,
    second: Deck::EldraziTron,
};
const CONTROL_PROWESS: Matchup = Matchup {
    first: Deck::AzoriusControl,
    second: Deck::IzzetProwess,
};
const BLINK_DIMIR: Matchup = Matchup {
    first: Deck::EsperBlink,
    second: Deck::DimirControl,
};

struct SampleGame {
    matchup: Matchup,
    style: Style,
    seed: u64,
}

/// One game of each deck pairing that the other tests do not play, in each
/// style. The check costs more on some states than on others, and these
/// seeds play games that a debug build checks in seconds.
const SAMPLE_GAMES: [SampleGame; 9] = [
    SampleGame {
        matchup: BOROS_TRON,
        style: Style::Classic,
        seed: 6,
    },
    SampleGame {
        matchup: BOROS_TRON,
        style: Style::Extended,
        seed: 6,
    },
    SampleGame {
        matchup: BOROS_TRON,
        style: Style::Purposeful,
        seed: 3,
    },
    SampleGame {
        matchup: CONTROL_PROWESS,
        style: Style::Classic,
        seed: 6,
    },
    SampleGame {
        matchup: CONTROL_PROWESS,
        style: Style::Extended,
        seed: 6,
    },
    SampleGame {
        matchup: CONTROL_PROWESS,
        style: Style::Purposeful,
        seed: 3,
    },
    SampleGame {
        matchup: BLINK_DIMIR,
        style: Style::Classic,
        seed: 6,
    },
    SampleGame {
        matchup: BLINK_DIMIR,
        style: Style::Extended,
        seed: 6,
    },
    SampleGame {
        matchup: BLINK_DIMIR,
        style: Style::Purposeful,
        seed: 3,
    },
];

/// The sample game whose tally `a_checked_game_tallies_what_it_checked`
/// reads.
const TALLIED_GAME: usize = 2;

/// What the tests read of one checked sample game.
struct Played {
    failure: Option<Failure>,
    tally: Tally,
    disagreements: Vec<Disagreement>,
}

fn play_sample(game: &SampleGame) -> Played {
    let checked = play_checked(game.matchup, game.seed, game.style, SAMPLE_PERIOD);
    Played {
        failure: checked.report.failure().cloned(),
        tally: checked.tally,
        disagreements: checked
            .findings
            .into_iter()
            .map(|finding| finding.disagreement)
            .collect(),
    }
}

static TALLIED: LazyLock<Played> = LazyLock::new(|| play_sample(&SAMPLE_GAMES[TALLIED_GAME]));

#[test]
fn the_target_checks_find_no_disagreement_in_sample() {
    let found: Vec<(Style, Vec<Disagreement>)> = thread::scope(|scope| {
        let handles: Vec<_> = SAMPLE_GAMES
            .iter()
            .enumerate()
            .map(|(index, game)| {
                scope.spawn(move || {
                    let found = if index == TALLIED_GAME {
                        TALLIED.disagreements.clone()
                    } else {
                        play_sample(game).disagreements
                    };
                    (game.style, found)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a sample game panicked"))
            .collect()
    });

    for (style, found) in found {
        assert_eq!(found, vec![], "{style:?}");
    }
}

#[test]
fn a_checked_game_tallies_what_it_checked() {
    let Played { failure, tally, .. } = &*TALLIED;

    assert_eq!(*failure, None);
    assert!(tally.states > 0);
    assert!(tally.casts > 0);
    assert!(tally.listed_targets > 0);
    assert!(tally.unlisted_targets > 0);
    assert!(tally.filled_pools + tally.unpaid > 0);
}

#[test]
fn a_soak_report_counts_every_game_it_checked() {
    let report = soak_legal_sets(
        &[Matchup {
            first: Deck::DimirControl,
            second: Deck::DimirControl,
        }],
        FIRST_SEED,
        SAMPLE_SEEDS,
        Styles::Mixed,
        SAMPLE_PERIOD,
    );

    assert_eq!(report.failure_count(), 0, "{report}");
    assert!(report.tally.states > 0);
    assert!(report.tally.listed_targets > 0);
    assert!(report.tally.unlisted_targets > 0);
}
