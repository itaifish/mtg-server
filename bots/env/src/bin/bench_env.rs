//! Plays uniform random games of each seat-cell on one thread and prints
//! games per second and the decisions per game as JSON lines.
//!
//! Usage: `bench-env [seconds per cell]`.

use std::env;
use std::time::{Duration, Instant};

use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Deck, EnvConfig, Matchup};

const DEFAULT_SECONDS: u64 = 20;

/// The experiment's seat-cells, then Boros Energy against Eldrazi Tron.
const CELLS: [(Deck, Deck); 6] = [
    (Deck::RubyStorm, Deck::EsperGoryos),
    (Deck::EsperGoryos, Deck::RubyStorm),
    (Deck::RubyStorm, Deck::RubyStorm),
    (Deck::EsperGoryos, Deck::EsperGoryos),
    (Deck::BorosEnergy, Deck::EldraziTron),
    (Deck::EldraziTron, Deck::BorosEnergy),
];

#[derive(Default)]
struct Totals {
    games: u64,
    faults: u64,
    turn_caps: u64,
    policy: [u64; 2],
    forced: u64,
    macro_paid: u64,
    oracle_nodes: u64,
    most_oracle_nodes: u32,
}

fn main() {
    let seconds = env::args()
        .nth(1)
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_SECONDS);
    let config = EnvConfig::default();
    for (first, second) in CELLS {
        let matchup = Matchup { first, second };
        let mut totals = Totals::default();
        let start = Instant::now();
        let mut seed = 0;
        while start.elapsed() < Duration::from_secs(seconds) {
            let (env, result) = play_random(&preset_lists(matchup), seed, &config, |_| {});
            seed += 1;
            totals.games += 1;
            match result {
                Ok(outcome) => totals.turn_caps += u64::from(outcome.turn_cap),
                Err(_) => totals.faults += 1,
            }
            if let Some(env) = env {
                let counts = env.counts();
                for (total, count) in totals.policy.iter_mut().zip(counts.policy) {
                    *total += u64::from(count);
                }
                totals.forced += u64::from(counts.forced);
                totals.macro_paid += u64::from(counts.macro_paid);
                totals.oracle_nodes += counts.oracle_nodes;
                totals.most_oracle_nodes = totals.most_oracle_nodes.max(counts.most_oracle_nodes);
            }
        }
        let elapsed = start.elapsed().as_secs_f64();
        let games = totals.games as f64;
        let all = (totals.policy[0] + totals.policy[1] + totals.forced + totals.macro_paid) as f64;
        println!(
            "{{\"first\":\"{}\",\"second\":\"{}\",\"games\":{},\"faults\":{},\"turn_caps\":{},\"games_per_second\":{:.3},\"policy_decisions_per_game\":[{:.1},{:.1}],\"forced_share\":{:.3},\"macro_share\":{:.3},\"oracle_nodes_per_game\":{:.0},\"most_oracle_nodes\":{}}}",
            first.preset_id(),
            second.preset_id(),
            totals.games,
            totals.faults,
            totals.turn_caps,
            games / elapsed,
            totals.policy[0] as f64 / games,
            totals.policy[1] as f64 / games,
            totals.forced as f64 / all,
            totals.macro_paid as f64 / all,
            totals.oracle_nodes as f64 / games,
            totals.most_oracle_nodes,
        );
    }
}
