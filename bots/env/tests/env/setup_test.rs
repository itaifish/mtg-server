use mtg_bots_contract::view::CandidateIndex;
use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Env, EnvConfig, EnvFault, Seat, POLICY_STREAM};

use crate::corpus::experiment;

/// A turn cap low enough that random play reaches it.
const SHORT_CAP: u32 = 3;

#[test]
fn the_turn_cap_is_a_draw() {
    let config = EnvConfig {
        turn_cap: SHORT_CAP,
        ..EnvConfig::default()
    };
    let (_, result) = play_random(&preset_lists(experiment()[0]), 1, &config, |env| {
        let seat = env.to_act().expect("a seat acts");
        let view = env.observe(seat);
        assert_eq!(
            u32::from(view.turns_remaining),
            SHORT_CAP - u32::from(view.turn)
        );
    });
    let outcome = result.expect("the game ends without a fault");
    assert!(outcome.turn_cap);
    assert_eq!(outcome.winner, None);
    assert_eq!(outcome.turns, SHORT_CAP);
}

#[test]
fn the_seeds_are_separate_streams() {
    let env = Env::new(&preset_lists(experiment()[0]), 5, &EnvConfig::default())
        .expect("the game starts");
    assert_eq!(env.game_seed(), 5);
    assert_eq!(env.policy_seed(), 5 ^ POLICY_STREAM);
}

#[test]
fn the_seat_that_does_not_act_has_no_choice() {
    let mut env = Env::new(&preset_lists(experiment()[0]), 2, &EnvConfig::default())
        .expect("the game starts");
    let seat = env.to_act().expect("a seat acts");
    let other = seat.opponent();
    assert!(env.legal(other).candidates.is_empty());
    assert!(matches!(
        env.step(other, CandidateIndex(0)),
        Err(EnvFault::DeadEnd { .. })
    ));
    let count = env.legal(seat).candidates.len();
    let past_the_end = CandidateIndex(u16::try_from(count).expect("a point has few candidates"));
    assert!(matches!(
        env.step(seat, past_the_end),
        Err(EnvFault::DeadEnd { .. })
    ));
    assert_eq!(env.to_act(), Some(seat));
}

/// Every decision the policy sees has at least two candidates, and the game
/// step counts both seats and the decisions the environment took itself.
#[test]
fn the_policy_sees_only_real_choices() {
    let config = EnvConfig::default();
    for matchup in experiment() {
        let mut last_step = None;
        let (env, result) = play_random(&preset_lists(matchup), 3, &config, |env| {
            let seat = env.to_act().expect("a seat acts");
            assert!(env.legal(seat).candidates.len() >= 2);
            assert!(last_step.is_none_or(|last| env.game_step() > last));
            last_step = Some(env.game_step());
        });
        result.expect("the game ends without a fault");
        let counts = env.expect("the game starts").counts();
        let policy: u32 = counts.policy.iter().sum();
        assert!(policy > 0);
        assert!(counts.forced > 0);
        assert!([Seat::Play, Seat::Draw]
            .iter()
            .all(|seat| counts.policy[seat.index()] > 0));
    }
}
