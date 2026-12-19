use mtg_bots_contract::vocab::TokenType;
use mtg_encode::TokenCensus;

use crate::support::{encode_sample, generator};

const SEEDS: u64 = 100;
const PLAYER_TOKENS: usize = 2;

#[test]
fn the_census_counts_every_token_once() {
    for seed in 0..SEEDS {
        let sample = generator().sample(seed);
        let row = encode_sample(&sample);
        let census = TokenCensus::of(&row);
        assert_eq!(census.total(), row.tokens().len());
        assert_eq!(census.count(TokenType::Global), 1);
        assert_eq!(census.count(TokenType::Player), PLAYER_TOKENS);
        assert_eq!(census.count(TokenType::Prefix), sample.view.prefix.len());
    }
}
