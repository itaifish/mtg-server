use super::env;
use super::matchup::{Deck, Matchup, BLINK_MATCHUPS, MATCHUPS, PROWESS_MATCHUPS};
use super::soak_matchups;
use super::summary::{print_capped_seeds, print_decked_seeds};

const SEEDS: u64 = 250;
const FIRST_SEED: u64 = 1;

#[test]
fn the_prowess_matchups_are_every_matchup_that_includes_prowess() {
    let expected: Vec<Matchup> = MATCHUPS
        .iter()
        .copied()
        .filter(|matchup| {
            matchup.first == Deck::IzzetProwess || matchup.second == Deck::IzzetProwess
        })
        .collect();

    assert_eq!(PROWESS_MATCHUPS.to_vec(), expected);
}

#[test]
fn the_blink_matchups_are_every_matchup_that_includes_esper_blink() {
    let expected: Vec<Matchup> = Deck::ALL
        .into_iter()
        .flat_map(|other| {
            let mut rows = vec![Matchup {
                first: Deck::EsperBlink,
                second: other,
            }];
            if other != Deck::EsperBlink {
                rows.push(Matchup {
                    first: other,
                    second: Deck::EsperBlink,
                });
            }
            rows
        })
        .collect();

    assert_eq!(BLINK_MATCHUPS.to_vec(), expected);
}

/// Run with `MTG_SOAK_FIRST_DECK=control MTG_SOAK_SECOND_DECK=affinity cargo
/// test --release -- --ignored soak_one_matchup --nocapture`.
#[test]
#[ignore = "plays 250 games of one matchup; run in release"]
fn soak_one_matchup_plays_cleanly() {
    let matchup = Matchup {
        first: env::deck_or(env::FIRST_DECK, Deck::AzoriusControl),
        second: env::deck_or(env::SECOND_DECK, Deck::AzoriusControl),
    };
    let seeds = env::number_or(env::SEEDS, SEEDS);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&[matchup], first, seeds, env::styles());
    println!("{summary}");
    print_capped_seeds(&reports);
    print_decked_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
