use mtg_bot::reward::{
    FinalLife, RewardError, RewardSettings, FASTEST_TURN, SLOWEST_TURN, STARTING_LIFE,
};
use mtg_bot::turns::game_turn;
use mtg_bots_contract::episode::{EpisodeEnd, Reward};
use mtg_bots_contract::vocab::Seat;
use mtg_env::Outcome;

const SPEED_BONUS: f32 = 0.10;
const LIFE_BONUS: f32 = 0.05;
const BASE: f32 = 1.0 - SPEED_BONUS - LIFE_BONUS;
/// Rewards are sums of a few `f32` terms.
const TOLERANCE: f32 = 1e-6;
const EVEN_LIFE: FinalLife = FinalLife { life: [20, 20] };
const SEATS: [Seat; 2] = [Seat::Play, Seat::Draw];

fn shaped() -> RewardSettings {
    RewardSettings::new(SPEED_BONUS, LIFE_BONUS).expect("the bonuses are valid")
}

fn win(winner: Seat, turns: u32) -> Outcome {
    Outcome {
        winner: Some(winner),
        turn_cap: false,
        turns,
    }
}

fn life(winner: Seat, winner_life: i32, loser_life: i32) -> FinalLife {
    let mut life = [loser_life; 2];
    life[winner.index()] = winner_life;
    FinalLife { life }
}

fn close(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= TOLERANCE
}

#[test]
fn no_bonus_scores_a_game_by_its_result_alone() {
    let plain = RewardSettings::default();
    let table = [
        (Seat::Play, 3, life(Seat::Play, 20, -12)),
        (Seat::Draw, 4, life(Seat::Draw, 1, 0)),
        (Seat::Play, 41, life(Seat::Play, 3, 0)),
    ];
    for (winner, turns, final_life) in table {
        let outcome = win(winner, turns);
        assert_eq!(
            plain.end(&outcome, final_life, winner),
            EpisodeEnd::Terminal(Reward::WIN)
        );
        assert_eq!(
            plain.end(&outcome, final_life, winner.opponent()),
            EpisodeEnd::Terminal(Reward::LOSS)
        );
    }
}

#[test]
fn the_largest_reward_is_exactly_one() {
    for seat in SEATS {
        let turns = game_turn(seat, FASTEST_TURN);
        let reward = shaped().winner(seat, turns, life(seat, STARTING_LIFE, 0));
        assert_eq!(reward.value(), Reward::MAX);
    }
}

#[test]
fn the_speed_bonus_falls_linearly_from_the_fastest_turn_to_the_slowest() {
    let table = [
        (1, 1.0),
        (FASTEST_TURN, 1.0),
        (5, 0.5),
        (SLOWEST_TURN, 0.0),
        (SLOWEST_TURN + 30, 0.0),
    ];
    for seat in SEATS {
        for (seat_turn, share) in table {
            let reward = shaped().winner(seat, game_turn(seat, seat_turn), EVEN_LIFE);
            let expected = BASE + SPEED_BONUS * share;
            assert!(
                close(reward.value(), expected),
                "{seat:?} turn {seat_turn}: {} is not {expected}",
                reward.value()
            );
        }
    }
}

#[test]
fn a_turn_two_win_is_worth_more_than_a_turn_three_win() {
    let second = shaped().winner(Seat::Play, game_turn(Seat::Play, 2), EVEN_LIFE);
    let third = shaped().winner(Seat::Play, game_turn(Seat::Play, 3), EVEN_LIFE);
    assert!(second.value() > third.value());
}

#[test]
fn the_life_bonus_follows_the_lead_of_the_winner_over_twenty_life() {
    let late = game_turn(Seat::Draw, SLOWEST_TURN);
    let table = [
        (20, 0, 1.0),
        (20, -15, 1.0),
        (35, 0, 1.0),
        (10, 0, 0.5),
        (12, 7, 0.25),
        (3, 9, 0.0),
    ];
    for (winner_life, loser_life, share) in table {
        let final_life = life(Seat::Draw, winner_life, loser_life);
        let reward = shaped().winner(Seat::Draw, late, final_life);
        let expected = BASE + LIFE_BONUS * share;
        assert!(
            close(reward.value(), expected),
            "{winner_life} to {loser_life}: {} is not {expected}",
            reward.value()
        );
    }
}

#[test]
fn the_loser_gets_the_negative_of_the_winner() {
    let outcome = win(Seat::Draw, 6);
    let final_life = life(Seat::Draw, 14, -3);
    let EpisodeEnd::Terminal(winner) = shaped().end(&outcome, final_life, Seat::Draw) else {
        panic!("a win is terminal");
    };
    let EpisodeEnd::Terminal(loser) = shaped().end(&outcome, final_life, Seat::Play) else {
        panic!("a loss is terminal");
    };
    assert!(winner.value() > 0.0);
    assert_eq!(loser.value(), -winner.value());
}

#[test]
fn a_draw_and_the_turn_cap_stay_at_zero() {
    let draw = Outcome {
        winner: None,
        turn_cap: false,
        turns: 9,
    };
    let capped = Outcome {
        winner: None,
        turn_cap: true,
        turns: 150,
    };
    for seat in SEATS {
        assert_eq!(
            shaped().end(&draw, EVEN_LIFE, seat),
            EpisodeEnd::Terminal(Reward::DRAW)
        );
        assert_eq!(shaped().end(&capped, EVEN_LIFE, seat), EpisodeEnd::TurnCap);
    }
}

#[test]
fn bonuses_that_leave_a_win_nothing_are_refused() {
    assert!(matches!(
        RewardSettings::new(-0.1, 0.0),
        Err(RewardError::Negative { .. })
    ));
    assert!(matches!(
        RewardSettings::new(0.0, f32::NAN),
        Err(RewardError::Negative { .. })
    ));
    assert!(matches!(
        RewardSettings::new(0.6, 0.4),
        Err(RewardError::NoBase { .. })
    ));
    assert!(RewardSettings::new(0.6, 0.39).is_ok());
}
