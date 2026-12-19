use mtg_bots_contract::episode::Episode;
use mtg_bots_contract::shard::{ShardReader, ShardWriter};

use crate::fixtures::{episode, golden, metadata, read_fixture, write_fixture};

fn read(bytes: &[u8]) -> Vec<Episode> {
    ShardReader::new(bytes)
        .expect("the shard opens")
        .collect::<Result<_, _>>()
        .expect("every episode is valid")
}

/// Writes the Rust shard of every golden shard first, so one regenerating
/// run writes all of them, then checks that the Rust and the Python shards
/// both decode to the golden episodes. The compressed bytes are not pinned:
/// a zstd or Arrow upgrade may change them with no contract change.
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
            write_fixture(&format!("{}.rust.arrows", shard.name), &bytes);
            assert_eq!(read(&bytes), episodes, "{} written by Rust", shard.name);
            (shard, episodes)
        })
        .collect();

    for (shard, episodes) in shards {
        let rust = read_fixture(&format!("{}.rust.arrows", shard.name));
        assert_eq!(read(&rust), episodes, "{} committed by Rust", shard.name);
        let python = read_fixture(&format!("{}.python.arrows", shard.name));
        let reader = ShardReader::new(python.as_slice()).expect("the Python shard opens");
        assert_eq!(reader.metadata(), &metadata(&shard.metadata));
        assert_eq!(read(&python), episodes, "{} written by Python", shard.name);
    }
}
