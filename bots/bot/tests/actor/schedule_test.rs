use std::collections::BTreeSet;

use mtg_bot::catalog::Checkpoints;
use mtg_bot::decks::experiment_cells;
use mtg_bot::players::{BotKind, Player};
use mtg_bot::scenario::draw::ScenarioDraw;
use mtg_bot::schedule::{ActorMode, Schedule, ScheduleError, PAST_SHARE};
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::soak::Deck;

use crate::support::{checkpoint, ACTOR_ID, RUN_ID};

const GAMES: u64 = 2_000;
/// Four standard errors of a 20% share over 2,000 games is 3.6 points.
const SHARE_SLACK: f64 = 0.036;
const NOW_MS: u64 = 1_800_000_000_000;

fn schedule(mode: ActorMode) -> Schedule {
    Schedule {
        run_id: RUN_ID.to_owned(),
        actor_id: ACTOR_ID.to_owned(),
        cells: experiment_cells(),
        mode,
        scenarios: ScenarioDraw::default(),
    }
}

fn pool() -> Checkpoints {
    Checkpoints {
        latest: Some(checkpoint(30)),
        past: vec![checkpoint(10), checkpoint(20)],
    }
}

#[test]
fn a_schedule_repeats_from_its_ids() {
    let schedule = schedule(ActorMode::SelfPlay {
        past_share: PAST_SHARE,
    });
    for game in 0..10 {
        assert_eq!(
            schedule.game(game, &pool(), NOW_MS),
            schedule.game(game, &pool(), NOW_MS)
        );
    }
    assert_ne!(
        schedule.game(0, &pool(), NOW_MS).map(|spec| spec.game_seed),
        schedule.game(1, &pool(), NOW_MS).map(|spec| spec.game_seed)
    );
}

#[test]
fn self_play_plays_a_past_checkpoint_in_about_a_fifth_of_games_and_records_only_latest() {
    let schedule = schedule(ActorMode::SelfPlay {
        past_share: PAST_SHARE,
    });
    let mut past_games = 0;
    let mut cells = BTreeSet::new();
    for game in 0..GAMES {
        let spec = schedule.game(game, &pool(), NOW_MS).expect("a game");
        cells.insert((
            spec.matchup.first.preset_id(),
            spec.matchup.second.preset_id(),
        ));
        let latest = Player::Checkpoint(checkpoint(30));
        let latest_seats = spec
            .seats
            .iter()
            .filter(|plan| plan.player == latest)
            .count();
        for plan in &spec.seats {
            assert_eq!(plan.record, plan.player == latest);
        }
        if latest_seats == 1 {
            past_games += 1;
        } else {
            assert_eq!(latest_seats, 2);
        }
    }
    let share = past_games as f64 / GAMES as f64;
    assert!((share - PAST_SHARE).abs() < SHARE_SLACK, "{share}");
    assert_eq!(cells.len(), 4);
}

#[test]
fn behavior_cloning_needs_no_checkpoint_and_records_both_purposeful_seats() {
    let spec = schedule(ActorMode::BehaviorCloning)
        .game(0, &Checkpoints::default(), NOW_MS)
        .expect("a game");
    for plan in &spec.seats {
        assert_eq!(plan.player, Player::Bot(BotKind::Purposeful));
        assert!(plan.record);
    }
}

#[test]
fn a_network_mode_waits_for_the_first_checkpoint() {
    assert_eq!(
        schedule(ActorMode::SelfPlay { past_share: 0.0 }).game(0, &Checkpoints::default(), NOW_MS),
        Err(ScheduleError::NoCheckpoint)
    );
}

#[test]
fn a_probe_plays_its_deck_in_every_seat_it_can_take_and_records_only_itself() {
    let frozen = Player::Checkpoint(checkpoint(5));
    let schedule = schedule(ActorMode::Probe {
        deck: Deck::RubyStorm,
        opponent: frozen.clone(),
    });
    let mut seats = BTreeSet::new();
    for game in 0..200 {
        let spec = schedule.game(game, &pool(), NOW_MS).expect("a game");
        let probe = Seat::ALL
            .iter()
            .copied()
            .find(|seat| spec.seat(*seat).record)
            .expect("one seat records");
        assert_eq!(spec.seat(probe).player, Player::Checkpoint(checkpoint(30)));
        assert_eq!(spec.seat(probe.opponent()).player, frozen);
        let deck = match probe {
            Seat::Play => spec.matchup.first,
            Seat::Draw => spec.matchup.second,
        };
        assert_eq!(deck, Deck::RubyStorm);
        seats.insert((
            spec.matchup.first.preset_id(),
            spec.matchup.second.preset_id(),
            probe.index(),
        ));
    }
    assert_eq!(
        seats.len(),
        4,
        "storm-goryos play, goryos-storm draw, both mirror seats"
    );
}
