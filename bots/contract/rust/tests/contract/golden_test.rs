use std::fs;

use mtg_bots_contract::episode::Episode;
use mtg_bots_contract::shard::{ShardReader, ShardWriter};

use crate::fixtures::{assert_fixture, episode, fixtures_dir, golden, metadata};

fn read(bytes: &[u8]) -> Vec<Episode> {
    ShardReader::new(bytes)
        .expect("the shard opens")
        .collect::<Result<_, _>>()
        .expect("every episode is valid")
}

/// Pins the Rust shard bytes of every golden shard first, so one
/// regenerating run writes all of them, then checks that the Rust and the
/// Python shards both decode to the golden episodes.
#[test]
fn golden_shards_match_in_both_languages() {
    let shards: Vec<_> = golden()
        .shards
        .into_iter()
        .map(|shard| {
            let episodes: Vec<Episode> = shard.episodes.iter().map(episode).collect();
            let mut writer =
                ShardWriter::new(Vec::new(), metadata(&shard.metadata)).expect("the writer opens");
            for episode in &episodes {
                writer.write(episode).expect("the episode fits the shard");
            }
            let bytes = writer.finish().expect("the shard closes");
            assert_fixture(&format!("{}.rust.arrows", shard.name), &bytes);
            assert_eq!(read(&bytes), episodes, "{} written by Rust", shard.name);
            (shard, episodes)
        })
        .collect();

    for (shard, episodes) in shards {
        let python = fs::read(fixtures_dir().join(format!("{}.python.arrows", shard.name)))
            .expect("the Python tests wrote the shard");
        let reader = ShardReader::new(python.as_slice()).expect("the Python shard opens");
        assert_eq!(reader.metadata(), &metadata(&shard.metadata));
        assert_eq!(read(&python), episodes, "{} written by Python", shard.name);
    }
}
