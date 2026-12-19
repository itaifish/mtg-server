use std::mem::size_of;

use mtg_encode::{row_bytes, row_sha256};

use crate::support::{encode_sample, generator};

const SEEDS: u64 = 200;

#[test]
fn encoding_the_same_state_twice_gives_the_same_bytes() {
    for seed in 0..SEEDS {
        let first = encode_sample(&generator().sample(seed));
        let second = encode_sample(&generator().sample(seed));
        assert_eq!(row_bytes(&first), row_bytes(&second), "seed {seed}");
    }
}

#[test]
fn different_states_give_different_digests() {
    let first = encode_sample(&generator().sample(1));
    let second = encode_sample(&generator().sample(2));
    assert_ne!(row_sha256(&first), row_sha256(&second));
}

#[test]
fn the_byte_form_holds_every_slot() {
    let row = encode_sample(&generator().sample(3));
    let token = &row.tokens()[0];
    let token_bytes = row.tokens().len()
        * (token.cat.len() * size_of::<i32>() + token.num.len() * size_of::<f32>());
    let candidate = &row.candidates()[0];
    let candidate_bytes = row.candidates().len()
        * (size_of::<u8>()
            + size_of::<i32>()
            + candidate.refs.len() * size_of::<i32>()
            + candidate.num.len() * size_of::<f32>());
    let header = size_of::<u16>() + 2 * size_of::<u32>();
    assert_eq!(
        row_bytes(&row).len(),
        header + token_bytes + candidate_bytes
    );
}
