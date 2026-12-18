use super::env;
use super::matchup::{Deck, Matchup};
use super::runner::Limits;
use super::style::Styles;
use super::summary::{print_anomaly_seeds, Summary};
use super::{play_games, soak, soak_matchups, MATCHUPS, RAKDOS_MATCHUPS};

/// One purposeful-style seed for each of the 36 sample matchups. The games
/// cost more on some states than on others, so each pairing uses a seed
/// that a debug build plays in seconds.
const SAMPLE_GAMES: [(Deck, Deck, u64); 36] = [
    (Deck::BorosEnergy, Deck::EldraziTron, 10),
    (Deck::EldraziTron, Deck::BorosEnergy, 20),
    (Deck::BorosEnergy, Deck::BorosEnergy, 16),
    (Deck::EldraziTron, Deck::EldraziTron, 20),
    (Deck::PinnacleAffinity, Deck::BorosEnergy, 14),
    (Deck::BorosEnergy, Deck::PinnacleAffinity, 19),
    (Deck::PinnacleAffinity, Deck::EldraziTron, 20),
    (Deck::EldraziTron, Deck::PinnacleAffinity, 19),
    (Deck::PinnacleAffinity, Deck::PinnacleAffinity, 20),
    (Deck::RakdosDelirium, Deck::BorosEnergy, 8),
    (Deck::BorosEnergy, Deck::RakdosDelirium, 4),
    (Deck::RakdosDelirium, Deck::EldraziTron, 11),
    (Deck::EldraziTron, Deck::RakdosDelirium, 16),
    (Deck::RakdosDelirium, Deck::PinnacleAffinity, 20),
    (Deck::PinnacleAffinity, Deck::RakdosDelirium, 19),
    (Deck::RakdosDelirium, Deck::RakdosDelirium, 5),
    (Deck::AzoriusControl, Deck::BorosEnergy, 20),
    (Deck::BorosEnergy, Deck::AzoriusControl, 14),
    (Deck::AzoriusControl, Deck::EldraziTron, 10),
    (Deck::EldraziTron, Deck::AzoriusControl, 20),
    (Deck::AzoriusControl, Deck::PinnacleAffinity, 2),
    (Deck::PinnacleAffinity, Deck::AzoriusControl, 13),
    (Deck::AzoriusControl, Deck::RakdosDelirium, 1),
    (Deck::RakdosDelirium, Deck::AzoriusControl, 19),
    (Deck::AzoriusControl, Deck::AzoriusControl, 17),
    (Deck::IzzetProwess, Deck::BorosEnergy, 17),
    (Deck::BorosEnergy, Deck::IzzetProwess, 19),
    (Deck::IzzetProwess, Deck::EldraziTron, 19),
    (Deck::EldraziTron, Deck::IzzetProwess, 16),
    (Deck::IzzetProwess, Deck::PinnacleAffinity, 20),
    (Deck::PinnacleAffinity, Deck::IzzetProwess, 19),
    (Deck::IzzetProwess, Deck::RakdosDelirium, 1),
    (Deck::RakdosDelirium, Deck::IzzetProwess, 1),
    (Deck::IzzetProwess, Deck::AzoriusControl, 10),
    (Deck::AzoriusControl, Deck::IzzetProwess, 4),
    (Deck::IzzetProwess, Deck::IzzetProwess, 14),
];
/// Seeds per matchup in the ignored soak: 9000 games in all.
const FULL_SEEDS_PER_MATCHUP: u64 = 250;
const FIRST_SEED: u64 = 1;
/// Seeds per matchup in the ignored Rakdos soak: 3500 games in all.
const RAKDOS_SEEDS_PER_MATCHUP: u64 = 500;

#[test]
fn soak_sample_plays_every_matchup_cleanly() {
    let games: Vec<(Matchup, u64)> = SAMPLE_GAMES
        .into_iter()
        .map(|(first, second, seed)| (Matchup { first, second }, seed))
        .collect();
    for &matchup in MATCHUPS.iter() {
        assert!(games.iter().any(|(sampled, _)| *sampled == matchup));
    }

    let reports = play_games(&games, Styles::default(), Limits::default());
    let mut summary = Summary::default();
    for report in &reports {
        summary.add(report);
    }
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Run with `cargo test --release -- --ignored soak_rakdos --nocapture`.
#[test]
#[ignore = "plays 3500 games; run in release"]
fn soak_rakdos_matchups_play_cleanly() {
    let seeds = env::number_or(env::SEEDS, RAKDOS_SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, reports) = soak_matchups(&RAKDOS_MATCHUPS, first, seeds, env::styles());
    println!("{summary}");
    print_anomaly_seeds(&reports);
    assert_eq!(summary.failure_count(), 0, "{summary}");
}

/// Run with `cargo test --release -- --ignored soak --nocapture`.
#[test]
#[ignore = "plays 9000 games; run in release"]
fn soak_full_plays_every_matchup_cleanly() {
    let seeds = env::number_or(env::SEEDS, FULL_SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let (summary, _) = soak(first, seeds, env::styles());
    println!("{summary}");
    assert_eq!(summary.failure_count(), 0, "{summary}");
}
