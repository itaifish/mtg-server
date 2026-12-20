use mtg_bots_contract::batch::{episode_to_batch, observations_to_batch};
use mtg_bots_contract::collate::collate;
use mtg_bots_contract::constants::LIST_SHA256_BYTES;
use mtg_bots_contract::episode::{Episode, EpisodeGame};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::DeckId;
use mtg_bots_contract::labels::{ListHash, PrivilegedLabels};
use mtg_bots_contract::spec::spec;
use mtg_bots_contract::tensors::ObsRow;

use crate::fixtures::{episode, golden};

const POISON_BYTE: u8 = 0xAB;
const POISON_PRESET: DeckId = DeckId(u16::MAX);

fn golden_episode() -> Episode {
    episode(&golden().shards[0].episodes[0])
}

fn relabel(original: &Episode, labels: PrivilegedLabels) -> Episode {
    let game = EpisodeGame {
        labels,
        ..original.game().clone()
    };
    Episode::new(game, original.steps().clone(), original.end()).expect("a valid episode")
}

fn rows(episode: &Episode) -> Vec<ObsRow> {
    episode
        .steps()
        .decisions()
        .map(|decision| decision.obs().clone())
        .collect()
}

/// Each privileged label poisoned with the others left alone.
fn poisoned(labels: PrivilegedLabels) -> Vec<PrivilegedLabels> {
    let hash = ListHash([POISON_BYTE; LIST_SHA256_BYTES]);
    vec![
        PrivilegedLabels {
            list_sha256: hash,
            ..labels
        },
        PrivilegedLabels {
            opponent_list_sha256: hash,
            ..labels
        },
        PrivilegedLabels {
            preset: Some(POISON_PRESET),
            ..labels
        },
        PrivilegedLabels {
            opponent_preset: None,
            ..labels
        },
    ]
}

#[test]
fn list_hashes_round_trip_through_hex() {
    let hash = ListHash([POISON_BYTE; LIST_SHA256_BYTES]);
    assert_eq!(ListHash::from_hex(&hash.to_hex()).expect("valid"), hash);
    for bad in ["", "ab", &"zz".repeat(LIST_SHA256_BYTES)] {
        assert!(matches!(
            ListHash::from_hex(bad),
            Err(ContractError::BadListHash { .. })
        ));
    }
}

/// The observation columns and the ONNX inputs of an episode are the same
/// whatever its labels say, and only the privileged columns of the
/// trajectory move.
#[test]
fn poisoning_a_privileged_label_leaves_the_model_inputs_identical() {
    let original = golden_episode();
    let observed = observations_to_batch(&rows(&original)).expect("the rows encode");
    let inputs = collate(&rows(&original));
    let trajectory = episode_to_batch(&original).expect("the episode encodes");
    for labels in poisoned(original.game().labels) {
        let changed = relabel(&original, labels);
        assert_eq!(
            observations_to_batch(&rows(&changed)).expect("the rows encode"),
            observed
        );
        assert_eq!(collate(&rows(&changed)), inputs);
        let batch = episode_to_batch(&changed).expect("the episode encodes");
        for field in trajectory.schema().fields() {
            let name = field.name();
            if !spec().privileged.columns.contains(name) {
                assert_eq!(
                    batch.column_by_name(name),
                    trajectory.column_by_name(name),
                    "{name}"
                );
            }
        }
        assert_ne!(batch, trajectory);
    }
}
