use mtg_bots_contract::batch::{batch_to_episode, episode_to_batch};
use mtg_bots_contract::episode::{Episode, EpisodeEnd, Reward};
use mtg_bots_contract::error::ContractError;

use crate::fixtures::{episode, golden};

const POLICY_SHARD: usize = 0;
const SHAPED_WIN: f32 = 0.875;

#[test]
fn a_reward_stays_inside_the_range_of_the_value_head() {
    for value in [Reward::MIN, -0.25, 0.0, SHAPED_WIN, Reward::MAX] {
        assert_eq!(Reward::new(value).expect("in range").value(), value);
    }
    for value in [-1.5, 1.000_001, f32::NAN, f32::INFINITY] {
        assert!(matches!(
            Reward::new(value),
            Err(ContractError::RewardRange { .. })
        ));
    }
}

#[test]
fn the_opponent_gets_the_negative_reward() {
    let win = Reward::new(SHAPED_WIN).expect("in range");
    assert_eq!(win.opponent().value(), -SHAPED_WIN);
    assert_eq!(Reward::WIN.opponent(), Reward::LOSS);
    assert_eq!(Reward::DRAW.opponent(), Reward::DRAW);
}

#[test]
fn a_shaped_reward_round_trips_through_a_batch() {
    let original = episode(&golden().shards[POLICY_SHARD].episodes[0]);
    for reward in [SHAPED_WIN, -SHAPED_WIN] {
        let end = EpisodeEnd::Terminal(Reward::new(reward).expect("in range"));
        let shaped = Episode::new(original.game().clone(), original.steps().clone(), end)
            .expect("the episode is valid");
        let batch = episode_to_batch(&shaped).expect("the episode encodes");
        let read = batch_to_episode(&batch).expect("the batch decodes");
        assert_eq!(read.end(), end);
        assert_eq!(read.end().reward(), reward);
    }
}

#[test]
fn a_terminal_reward_outside_the_range_is_not_an_end() {
    assert!(EpisodeEnd::from_flags(1.5, true, false).is_err());
    assert!(EpisodeEnd::from_flags(0.5, false, true).is_err());
}
