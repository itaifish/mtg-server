use mtg_bot::cloning::signature::signatures;
use mtg_bot::cloning::{path_for, DEFAULT_MAX_STEPS};
use mtg_bot::game::{Game, GameSpec, SeatPlan};
use mtg_bot::players::{BotKind, Player};
use mtg_bot::policy::NoNetwork;
use mtg_bot::schedule::ActorMode;
use mtg_bot::seeds::episode_id;
use mtg_bot::spot::StopFlag;
use mtg_bots_contract::episode::{Opponent, Steps};
use mtg_bots_contract::vocab::Mode;
use mtg_engine::soak::{Bot, Deck, Matchup, Style};
use mtg_env::{preset_lists, Env};
use tempfile::TempDir;

use crate::support::{actor, dir_store, settings, shard_episodes, short_games, SharedOutput};

const GAMES: u64 = 3;
const SEEDS: u64 = 3;
const CELL: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::EsperGoryos,
};

#[test]
fn a_cloning_actor_writes_purposeful_rows_with_no_behavior_probability() {
    let dir = TempDir::new().expect("a temporary directory");
    let summary = actor(
        ActorMode::BehaviorCloning,
        NoNetwork,
        None,
        dir_store(dir.path()),
        settings(GAMES as usize, GAMES),
        StopFlag::default(),
        SharedOutput::default(),
    )
    .run()
    .expect("the actor runs");
    assert_eq!(summary.games_finished, GAMES, "{summary:?}");
    let shards = shard_episodes(dir.path());
    let mut episodes = 0;
    for (metadata, shard) in &shards {
        assert_eq!(metadata.mode, Mode::BehaviorCloning);
        for episode in shard {
            episodes += 1;
            assert_eq!(episode.policy_version(), None);
            assert_eq!(
                episode.game().opponent,
                Opponent::bot("purposeful", "1").expect("a valid label")
            );
            let Steps::Cloned(decisions) = episode.steps() else {
                panic!("a cloning episode holds cloned steps");
            };
            assert!(!decisions.is_empty());
            for decision in decisions {
                assert!(usize::from(decision.action().0) < decision.obs().candidates().len());
            }
        }
    }
    assert_eq!(episodes, 2 * GAMES);
}

#[test]
fn every_path_the_search_finds_applies_the_bot_actions() {
    for seed in 0..SEEDS {
        let mut env =
            Env::new(&preset_lists(CELL), seed, &short_games().env).expect("the game starts");
        let mut bot = Bot::new(seed, Style::Purposeful);
        let mut mapped = 0;
        while let Some(seat) = env.to_act() {
            let mut scratch = env.state().clone();
            let before = bot.log().len();
            bot.step(&mut scratch).expect("the bot steps");
            let taken = bot.log()[before..].to_vec();
            let Ok(path) = path_for(&env, seat, &taken, DEFAULT_MAX_STEPS) else {
                continue;
            };
            let base = env.action_log().len();
            for choice in path.choices() {
                env.step(seat, choice).expect("a found path steps");
            }
            let produced: Vec<_> = env.action_log()[base..]
                .iter()
                .filter(|entry| entry.player_id == env.player_id(seat))
                .cloned()
                .collect();
            let produced = signatures(&produced);
            for (expected, actual) in signatures(&taken).iter().zip(&produced) {
                assert!(expected.matches(actual), "{expected:?} against {actual:?}");
            }
            mapped += 1;
        }
        assert!(mapped > 0, "seed {seed} mapped no action");
    }
}

#[test]
fn a_purposeful_game_records_one_cloning_row_per_sub_point() {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    let spec = GameSpec {
        matchup: CELL,
        game_seed: 1,
        episode_id: episode_id(0, &[b"cloning"]),
        seats: [plan.clone(), plan],
        scenario: None,
    };
    let mut game = Game::new(spec, &short_games()).expect("the game starts");
    game.advance().expect("the bots play the game out");
    assert!(game.is_over());
    let counts = game.env().counts();
    let finished = game.finish().expect("the game finishes");
    let rows: Vec<usize> = finished
        .episodes
        .iter()
        .map(|episode| episode.steps().len())
        .collect();
    let decisions: Vec<usize> = counts
        .policy
        .iter()
        .map(|count| *count as usize)
        .filter(|count| *count > 0)
        .collect();
    assert_eq!(
        rows, decisions,
        "every non-forced decision is a row, and a seat with none has no episode"
    );
}
