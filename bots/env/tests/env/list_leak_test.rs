//! The opponent's list reaches a seat only through the cards the seat sees.
//! At every policy decision of random games, each object of the opponent the
//! seat cannot name (its hand, library and sideboard, and the card under a
//! face-down permanent or exiled card) becomes another registry card, the
//! decision is listed again, and the seat's view, decision point and encoded
//! row stay byte-identical. `MTG_ENV_GAMES` raises the games per matchup.
//! Random games rarely turn a card face down, so at the first decision of
//! each game the test also checks a copy of the game where each seat has
//! put its top library card face down on the battlefield and into exile.

use mtg_bots_contract::encode::encode;
use mtg_bots_contract::vocab::Vocabulary;
use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Deck, Env, EnvConfig, FaceDownZone, Matchup, Rewritten, Seat};

use crate::corpus::{experiment, games, smoke};

/// Mixed into each rewrite seed, so it differs from the game seed.
const REWRITE_STREAM: u64 = 0x5EED_115E;
const SEEDS: u64 = 1;
/// Matchups beyond the experiment and smoke cells, chosen for discard,
/// wishes, hideaway and other exile, reanimation and tutors, so hand,
/// sideboard and face-down cards change hands and zones.
const MORE: [(Deck, Deck); 8] = [
    (Deck::LivingEnd, Deck::AmuletTitan),
    (Deck::GruulValakut, Deck::DimirControl),
    (Deck::ChordToolbox, Deck::InstantReanimator),
    (Deck::BorosPonza, Deck::AllosaurusCombo),
    (Deck::LandlessBelcher, Deck::EsperControl),
    (Deck::RakdosDelirium, Deck::PinnacleAffinity),
    (Deck::GrixisReanimator, Deck::Burn),
    (Deck::DomainZoo, Deck::EldraziAggro),
];

/// The view, the point and the encoded row of `seat`, as text that
/// compares byte for byte.
fn observation(env: &Env, seat: Seat) -> String {
    let view = env.observe(seat);
    let point = env.legal(seat);
    let mut text = format!("{view:?}{point:?}");
    if !point.candidates.is_empty() {
        let row = encode(&view, point).expect("the observation encodes");
        text.push_str(&format!("{row:?}"));
    }
    text
}

fn matchups() -> Vec<Matchup> {
    experiment()
        .into_iter()
        .chain(smoke())
        .chain(MORE.map(|(first, second)| Matchup { first, second }))
        .collect()
}

/// A copy of `env` where each seat has put its top library card face down
/// on the battlefield and into exile.
fn with_face_down(env: &Env) -> Env {
    let mut faced = env.clone();
    for seat in Seat::ALL {
        for zone in [FaceDownZone::Battlefield, FaceDownZone::Exile] {
            faced
                .put_face_down(*seat, zone)
                .expect("the game lists its decision with the face-down card");
        }
    }
    faced
}

/// Rewrites what `seat` cannot name in a copy of `env`, checks the seat's
/// observation is unchanged, and adds the rewrite to `total`.
fn check(env: &Env, seat: Seat, rewrite_seed: u64, label: &str, total: &mut Rewritten) {
    let mut changed = env.clone();
    let rewritten = changed
        .rewrite_hidden(seat, rewrite_seed)
        .expect("the rewritten game lists its decision");
    assert_eq!(
        observation(env, seat),
        observation(&changed, seat),
        "{label} {seat:?}: {rewritten:?}"
    );
    total.hand += rewritten.hand;
    total.library += rewritten.library;
    total.sideboard += rewritten.sideboard;
    total.face_down += rewritten.face_down;
}

#[test]
fn rewriting_every_hidden_opponent_card_never_changes_an_observation() {
    let config = EnvConfig::default();
    let mut total = Rewritten::default();
    let mut checks = 0usize;
    for matchup in matchups() {
        for seed in 0..games(SEEDS) {
            let mut step = 0u64;
            let _ = play_random(&preset_lists(matchup), seed, &config, |env| {
                step += 1;
                let label = format!("{matchup:?} seed {seed} step {step}");
                let faced = (step == 1).then(|| with_face_down(env));
                for seat in Seat::ALL {
                    let rewrite_seed = seed ^ REWRITE_STREAM ^ (step << 1) ^ u64::from(seat.code());
                    check(env, *seat, rewrite_seed, &label, &mut total);
                    checks += 1;
                    if let Some(faced) = &faced {
                        check(
                            faced,
                            *seat,
                            rewrite_seed,
                            &format!("{label} face down"),
                            &mut total,
                        );
                        checks += 1;
                    }
                }
            });
        }
    }
    println!("{checks} observations checked, {total:?} objects rewritten");
    assert!(total.hand > 0 && total.library > 0 && total.sideboard > 0);
    assert!(
        total.face_down > 0,
        "no game had a face-down card: {total:?}"
    );
}
