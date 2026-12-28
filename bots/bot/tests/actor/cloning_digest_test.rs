//! A digest of every cloning row that fixed purposeful games write, checked
//! against `fixtures/cloning-digest.txt`. A speedup of the cloning search
//! or the environment must leave the rows, their candidate lists and the
//! chosen candidates unchanged. A change that is meant to alter the games
//! rewrites the fixture with `MTG_BLESS_CLONING_DIGEST=1`.

use std::env;
use std::fs;

use mtg_bot::cloning::DEFAULT_MAX_STEPS;
use mtg_bot::decks::{cell_label, experiment_cells};
use mtg_bot::game::{Game, GameSettings, GameSpec, SeatPlan};
use mtg_bot::game_encoder::GameEncoder;
use mtg_bot::players::{BotKind, Player};
use mtg_bot::reward::RewardSettings;
use mtg_bot::seeds::episode_id;
use mtg_bots_contract::metadata::ShardMetadata;
use mtg_bots_contract::shard::ShardWriter;
use mtg_bots_contract::vocab::Mode;
use mtg_env::{EnvConfig, Matchup, MACRO_VERSION};
use sha2::{Digest, Sha256};

use crate::support::{repo_root, ACTOR_ID, ENGINE_COMMIT, RUN_ID};

const DIGEST_FILE: &str = "bots/bot/fixtures/cloning-digest.txt";
const BLESS_VARIABLE: &str = "MTG_BLESS_CLONING_DIGEST";
/// Long enough for both decks to cast spells with targets and mana
/// sub-points, short enough for a debug build.
const TURN_CAP: u32 = 6;
const SEEDS_PER_CELL: u64 = 4;

fn spec(cell: Matchup, seed: u64) -> GameSpec {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    GameSpec {
        matchup: cell,
        game_seed: seed,
        episode_id: episode_id(0, &[&seed.to_le_bytes()]),
        seats: [plan.clone(), plan],
        scenario: None,
    }
}

fn metadata() -> ShardMetadata {
    ShardMetadata {
        engine_commit: ENGINE_COMMIT.to_owned(),
        macro_version: MACRO_VERSION,
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        mode: Mode::BehaviorCloning,
    }
}

/// The shard bytes of one game's episodes, or why the game was given up.
fn game_bytes(spec: GameSpec, settings: &GameSettings) -> Vec<u8> {
    let played = Game::new(spec, settings).and_then(|mut game| {
        game.advance()?;
        Ok(game)
    });
    let finished = match played.map(Game::finish) {
        Ok(Ok(finished)) => finished,
        Ok(Err(abandoned)) => {
            return format!("{:?} {}", abandoned.failure, abandoned.message).into_bytes()
        }
        Err(error) => return format!("{:?} {error}", error.failure()).into_bytes(),
    };
    let mut writer = ShardWriter::new(Vec::new(), metadata()).expect("the shard opens");
    for episode in &finished.episodes {
        writer.write(episode).expect("the episode writes");
    }
    let mut bytes = writer.finish().expect("the shard closes");
    bytes.extend(format!("{:?}{:?}", finished.outcome, finished.decisions).into_bytes());
    bytes
}

fn digest() -> String {
    let settings = GameSettings {
        env: EnvConfig {
            turn_cap: TURN_CAP,
            ..EnvConfig::default()
        },
        search_steps: DEFAULT_MAX_STEPS,
        encoder: GameEncoder::default(),
        reward: RewardSettings::default(),
    };
    let mut lines = vec![];
    for cell in experiment_cells() {
        for seed in 0..SEEDS_PER_CELL {
            let hash = Sha256::digest(game_bytes(spec(cell, seed), &settings));
            let hex: String = hash.iter().map(|byte| format!("{byte:02x}")).collect();
            lines.push(format!("{} {seed} {hex}", cell_label(cell)));
        }
    }
    lines.join("\n") + "\n"
}

#[test]
fn fixed_purposeful_games_write_the_recorded_cloning_rows() {
    let path = repo_root().join(DIGEST_FILE);
    let actual = digest();
    if env::var_os(BLESS_VARIABLE).is_some() {
        fs::write(&path, &actual).expect("the digest file writes");
        return;
    }
    let expected = fs::read_to_string(&path).expect("the digest file reads");
    assert_eq!(
        actual, expected,
        "the cloning rows changed; run with {BLESS_VARIABLE}=1 if the change is meant to alter games"
    );
}
