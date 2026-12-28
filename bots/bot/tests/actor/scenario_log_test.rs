//! The episode log line of a game: the final life totals, and for a
//! scenario game how it started.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use mtg_bot::game::{FinishedGame, Game, GameSpec, ScenarioStart, SeatPlan};
use mtg_bot::players::{BotKind, Player};
use mtg_bot::reward::RewardSettings;
use mtg_bot::scenario::set::recipes;
use mtg_bot::scenario::Kind;
use mtg_bot::seeds::episode_id;
use mtg_bot::shard::{keys, ShardLimits, ShardSink};
use mtg_bot::store::{DirStore, ObjectStore};
use mtg_bots_contract::vocab::{Mode, Seat, Vocabulary};
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::EnvConfig;
use serde_json::{json, Value};
use tempfile::tempdir;
use zstd::decode_all;

use crate::scenario_support::{first_line, settings, won_by_one_decision, POLICY_SEED};
use crate::support::{clock, metadata, short_games};

const GAME_SEED: u64 = 7;
/// The first recipe takes over on game turn 3 with the Storm seat on the
/// play, and the purposeful bots then play to this turn.
const RECIPE_TURN_CAP: u32 = 4;
const QUIET: &str = "quiet";
const MIRROR: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::RubyStorm,
};

mod field {
    pub const LIFE: &str = "life";
    pub const SCENARIO: &str = "scenario";
    pub const ACTIONS: &str = "actions";
    pub const NAME: &str = "name";
    pub const KIND: &str = "kind";
    pub const STORM_SEAT: &str = "storm_seat";
    pub const OPPONENT_OPENING: &str = "opponent_opening";
    pub const TAKEOVER: &str = "takeover";
    pub const SCRIPTED_ACTIONS: &str = "scripted_actions";
    pub const LAST_TURN_SPELLS: &str = "last_turn_spells";
}

fn bots() -> [SeatPlan; 2] {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    [plan.clone(), plan]
}

/// The one line of the episode log a sink writes for `game`.
fn log_line(game: &FinishedGame, mode: Mode) -> Value {
    let dir = tempdir().expect("a temporary directory");
    let mut sink = ShardSink::new(
        metadata(mode),
        Box::new(DirStore::new(dir.path())),
        Box::new(clock()),
        ShardLimits {
            max_episodes: 100,
            max_age: Duration::from_secs(3600),
        },
    );
    assert!(sink.add(game).expect("the game is added").is_none());
    let closed = sink
        .flush()
        .expect("the shard is put")
        .expect("a shard was open");
    let shards = format!("/{}/", keys::SHARDS);
    let episodes = format!("/{}/", keys::EPISODES);
    let key = Path::new(&closed.key.replacen(&shards, &episodes, 1))
        .with_extension(keys::EPISODE_LOG_SUFFIX);
    let log = DirStore::new(dir.path())
        .get(key.to_str().expect("the key is UTF-8"))
        .expect("the log reads")
        .expect("the log was put");
    let text = decode_all(log.as_slice()).expect("the log decompresses");
    let lines: Vec<Value> = String::from_utf8(text)
        .expect("the log is UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("a log line is JSON"))
        .collect();
    let [line] = lines.as_slice() else {
        panic!("one game writes one line");
    };
    line.clone()
}

#[test]
fn the_line_of_a_line_scenario_game_names_the_scenario_and_the_final_life() {
    let scenario = first_line();
    let finished = won_by_one_decision(&scenario, RewardSettings::default());
    let line = log_line(&finished, Mode::SelfPlay);
    assert_eq!(line[field::LIFE], json!(finished.life.life));
    let loser = scenario.storm_seat.opponent().index();
    assert!(finished.life.life[loser] <= 0, "{:?}", finished.life);
    let logged = &line[field::SCENARIO];
    assert_eq!(
        *logged,
        json!({
            field::NAME: scenario.name,
            field::KIND: Kind::Line.name(),
            field::STORM_SEAT: scenario.storm_seat.name(),
            field::TAKEOVER: scenario.steps.len() - 1,
            field::SCRIPTED_ACTIONS: finished.scripted_actions,
            field::LAST_TURN_SPELLS: finished.last_turn_spells,
        })
    );
    let actions = line[field::ACTIONS].as_array().expect("the actions");
    assert!(actions.len() > finished.scripted_actions);
    assert!(finished.last_turn_spells > 0);
}

#[test]
fn the_line_of_a_recipe_game_names_the_opening_of_the_other_seat() {
    let all = recipes().expect("the recipe file parses");
    let quiet = all
        .openings
        .iter()
        .find(|opening| opening.name == QUIET)
        .expect("the quiet opening");
    let recipe = &all.recipes[0];
    let scenario = Arc::new(recipe.scenario(MIRROR, Seat::Play, quiet));
    let takeover = *scenario.takeovers().last().expect("a takeover point");
    let spec = GameSpec {
        matchup: MIRROR,
        game_seed: GAME_SEED,
        episode_id: episode_id(0, &[b"recipe-log"]),
        seats: bots(),
        scenario: Some(ScenarioStart {
            scenario,
            takeover,
            policy_seed: POLICY_SEED,
        }),
    };
    let mut game_settings = settings(RewardSettings::default());
    game_settings.env = EnvConfig {
        turn_cap: RECIPE_TURN_CAP,
        ..EnvConfig::default()
    };
    let mut game = Game::new(spec, &game_settings).expect("the recipe replays");
    game.advance().expect("the bots play");
    let finished = game.finish().expect("the game finishes");
    let line = log_line(&finished, Mode::BehaviorCloning);
    let logged = &line[field::SCENARIO];
    assert_eq!(logged[field::NAME], json!(recipe.name));
    assert_eq!(logged[field::KIND], json!(Kind::Recipe.name()));
    assert_eq!(logged[field::STORM_SEAT], json!(Seat::Play.name()));
    assert_eq!(logged[field::OPPONENT_OPENING], json!(QUIET));
    assert_eq!(logged[field::TAKEOVER], json!(takeover));
    assert_eq!(line[field::LIFE], json!(finished.life.life));
}

#[test]
fn the_line_of_a_game_from_its_first_decision_has_the_life_and_no_scenario() {
    let spec = GameSpec {
        matchup: MIRROR,
        game_seed: GAME_SEED,
        episode_id: episode_id(0, &[b"plain-log"]),
        seats: bots(),
        scenario: None,
    };
    let mut game = Game::new(spec, &short_games()).expect("the game starts");
    game.advance().expect("the bots play");
    let finished = game.finish().expect("the game finishes");
    let line = log_line(&finished, Mode::BehaviorCloning);
    assert_eq!(line[field::LIFE], json!(finished.life.life));
    assert!(line.get(field::SCENARIO).is_none(), "{line}");
}
