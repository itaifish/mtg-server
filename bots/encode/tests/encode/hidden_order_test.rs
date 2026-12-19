//! Two states that differ only in what the acting seat cannot see must
//! encode to the same bytes, with the candidates listed in either order.
//! The hidden parts are both libraries below the cards a seat knows, the
//! opponent's hand against the opponent's library, the order the
//! environment stores objects in and the order it lists candidates in.

use mtg_encode::row_bytes;
use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::support::{encode_sample, encode_view, generator};

const SEEDS: u64 = 2_000;
const SHUFFLE_SEED: u64 = 0xdec0;

#[test]
fn hidden_order_does_not_change_the_encoding() {
    let mut shuffle = ChaCha8Rng::seed_from_u64(SHUFFLE_SEED);
    for seed in 0..SEEDS {
        let sample = generator().sample(seed);
        let expected = row_bytes(&encode_sample(&sample));
        let mut permuted = sample.clone();
        permuted.view = generator().permuted_view(&sample);
        permuted.point.candidates.shuffle(&mut shuffle);
        let row = encode_view(&permuted, &permuted.view).expect("the permuted view encodes");
        assert_eq!(row_bytes(&row), expected, "seed {seed}");
    }
}

#[test]
fn the_permutation_changes_the_hidden_state() {
    let mut changed = 0;
    for seed in 0..SEEDS {
        let sample = generator().sample(seed);
        let mut table = sample.table.clone();
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        table.permute_hidden(sample.seat, &mut rng);
        let opponent = sample.seat.opponent().index();
        if table.libraries[opponent] != sample.table.libraries[opponent] {
            changed += 1;
        }
    }
    assert!(
        changed * 10 > SEEDS * 9,
        "only {changed} of {SEEDS} changed"
    );
}

/// A control for the invariance test: the same comparison fails when the
/// change is one the acting seat can see.
#[test]
fn a_visible_change_does_change_the_encoding() {
    let sample = generator().sample(5);
    let expected = row_bytes(&encode_sample(&sample));
    let mut view = sample.view.clone();
    let opponent = sample.seat.opponent();
    view.players[opponent.index()].life += 1;
    let row = encode_view(&sample, &view).expect("encodes");
    assert_ne!(row_bytes(&row), expected);
}
