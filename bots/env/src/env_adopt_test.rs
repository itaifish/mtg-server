//! An adopted environment that follows a game sees what the environment
//! that plays the game sees.

use mtg_engine::game::state::GameState;
use mtg_engine::soak::{Deck, Matchup};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;
use crate::CandidateIndex;

const SEED: u64 = 23;
const CHOICE_SEED: u64 = 5;
/// Enough decisions for casts, combat and answers in both decks.
const DECISIONS: usize = 400;

fn storm_against_goryos() -> Env {
    Env::new(
        &preset_lists(Matchup {
            first: Deck::RubyStorm,
            second: Deck::EsperGoryos,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts")
}

/// Applies the actions `played` logged since `followed` of them to `shadow`,
/// and has `adopted` follow each state.
fn follow(played: &Env, adopted: &mut Env, shadow: &mut GameState, followed: &mut usize) {
    for action in &played.action_log()[*followed..] {
        action.apply(shadow).expect("a logged action replays");
        adopted.follow(shadow);
    }
    *followed = played.action_log().len();
}

#[test]
fn an_adopted_game_lists_what_the_played_game_lists() {
    let mut played = storm_against_goryos();
    let mut adopted =
        Env::adopt(played.starting_state(), &EnvConfig::default()).expect("the game is adopted");
    let mut shadow = played.starting_state().clone();
    let mut followed = 0;
    let mut choices = ChaCha8Rng::seed_from_u64(CHOICE_SEED);
    let mut compared = 0;
    for _ in 0..DECISIONS {
        let Some(seat) = played.to_act() else {
            break;
        };
        follow(&played, &mut adopted, &mut shadow, &mut followed);
        if !played.in_action() {
            let mut listed = adopted.clone();
            listed
                .open_decision()
                .expect("the adopted game lists its decision");
            assert_eq!(listed.to_act(), Some(seat));
            assert_eq!(listed.legal(seat), played.legal(seat));
            assert_eq!(listed.observe(seat), played.observe(seat));
            assert!(listed.action_log().is_empty());
            compared += 1;
        }
        let candidates = played.legal(seat).candidates.len();
        let choice = u16::try_from(choices.gen_range(0..candidates)).expect("few candidates");
        played
            .step(seat, CandidateIndex(choice))
            .expect("a listed candidate is accepted");
    }
    assert!(compared > DECISIONS / 4, "compared {compared} decisions");
}

#[test]
fn a_step_on_a_clone_leaves_the_followed_game_alone() {
    let played = storm_against_goryos();
    let adopted =
        Env::adopt(played.starting_state(), &EnvConfig::default()).expect("the game is adopted");
    let mut listed = adopted.clone();
    listed
        .open_decision()
        .expect("the adopted game lists its decision");
    let seat = listed.to_act().expect("a seat decides");

    listed
        .step(seat, CandidateIndex(0))
        .expect("a listed candidate is accepted");

    assert_eq!(adopted.to_act(), None);
    assert!(adopted.action_log().is_empty());
    assert_eq!(
        serde_json::to_value(adopted.state()).expect("a game serializes"),
        serde_json::to_value(played.starting_state()).expect("a game serializes"),
    );
}
