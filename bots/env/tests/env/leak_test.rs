use mtg_bots_contract::encode::encode;
use mtg_bots_contract::ids::{DeckId, Tables};
use mtg_bots_contract::vocab::Vocabulary;
use mtg_env::fuzz::play_random;
use mtg_env::{Env, EnvConfig, Seat};

use crate::corpus::{experiment, games, smoke};

/// Mixed into each perturbation seed, so it differs from the game seed.
const PERTURB_STREAM: u64 = 0x1EA4_7E57;

fn deck_id(env: &Env, seat: Seat) -> DeckId {
    Tables::embedded()
        .decks
        .latest(env.deck(seat).preset_id())
        .expect("every preset deck has an id")
}

/// The seat's view and decision point, and the encoded row the policy
/// reads, after its hidden information is changed. `None` when a decision
/// of the seat shows it hidden cards.
fn perturbed(env: &Env, seat: Seat, seed: u64) -> Option<(String, String)> {
    let mut copy = env.clone();
    let changed = copy
        .perturb_hidden(seat, seed)
        .expect("the perturbed game lists its decision");
    changed.then(|| observation(&copy, seat))
}

/// The view, the point and the encoded row of `seat`, as text that
/// compares byte for byte.
fn observation(env: &Env, seat: Seat) -> (String, String) {
    let view = env.observe(seat);
    let point = env.legal(seat);
    let encoded = if point.candidates.is_empty() {
        String::new()
    } else {
        format!(
            "{:?}",
            encode(&view, point, deck_id(env, seat)).expect("the observation encodes")
        )
    };
    (format!("{view:?}{point:?}"), encoded)
}

/// At every policy decision of the corpus games, swapping the opponent's
/// hand cards with library cards, shuffling both libraries and reseeding
/// the game's random stream leaves both seats' views, the acting seat's
/// decision point and its encoded row unchanged.
#[test]
fn hidden_information_does_not_change_the_observation() {
    let config = EnvConfig::default();
    let mut checked = 0;
    for matchup in experiment().into_iter().chain(smoke()) {
        for seed in 0..games(1) {
            let mut step = 0u64;
            let (_, result) = play_random(matchup, seed, &config, |env| {
                step += 1;
                for seat in [Seat::Play, Seat::Draw] {
                    let perturb_seed = seed ^ PERTURB_STREAM ^ (step << 1) ^ u64::from(seat.code());
                    if let Some(after) = perturbed(env, seat, perturb_seed) {
                        assert_eq!(
                            observation(env, seat),
                            after,
                            "{matchup:?} seed {seed} step {step} {seat:?}"
                        );
                        checked += 1;
                    }
                }
            });
            if let Err(fault) = result {
                assert!(
                    !experiment().contains(&matchup),
                    "{matchup:?} seed {seed}: {fault}"
                );
            }
        }
    }
    assert!(checked > 0);
}
