//! `GameTable::advance_for`: a scripted game plays to its end in one
//! advance, so the budget bounds how many such games one round plays, and
//! the next round starts at the slot after the last one played.

use std::time::Duration;

use mtg_bot::game::{Game, GameSpec, SeatPlan};
use mtg_bot::players::{BotKind, Player};
use mtg_bot::seeds::episode_id;
use mtg_bot::table::{Ended, GameTable};
use mtg_engine::soak::{Deck, Matchup};

use crate::support::short_games;

const SLOTS: usize = 3;
const CELL: Matchup = Matchup {
    first: Deck::RubyStorm,
    second: Deck::EsperGoryos,
};

fn scripted(seed: u64) -> Game {
    let plan = SeatPlan {
        player: Player::Bot(BotKind::Purposeful),
        record: true,
    };
    let spec = GameSpec {
        matchup: CELL,
        game_seed: seed,
        episode_id: episode_id(0, &[b"table", &seed.to_le_bytes()]),
        seats: [plan.clone(), plan],
        scenario: None,
    };
    Game::new(spec, &short_games()).expect("the game starts")
}

fn seed_of(ended: &Ended) -> u64 {
    match ended {
        Ended::Finished(game) => game.spec.game_seed,
        Ended::Abandoned(game) => game.spec.game_seed,
    }
}

#[test]
fn a_spent_budget_plays_one_scripted_game_and_rotates() {
    let mut table = GameTable::new(SLOTS);
    for seed in 0..SLOTS as u64 {
        table.insert(scripted(seed));
    }
    let mut ended = vec![];
    table.advance_for(&mut ended, Duration::ZERO);
    assert_eq!(ended.iter().map(seed_of).collect::<Vec<_>>(), [0]);
    table.insert(scripted(SLOTS as u64));
    table.advance_for(&mut ended, Duration::ZERO);
    assert_eq!(
        ended.iter().map(seed_of).collect::<Vec<_>>(),
        [0, 1],
        "the refilled first slot waits for the slots after it"
    );
}

#[test]
fn a_long_budget_plays_every_slot_once() {
    let mut table = GameTable::new(SLOTS);
    for seed in 0..SLOTS as u64 {
        table.insert(scripted(seed));
    }
    let mut ended = vec![];
    table.advance_for(&mut ended, Duration::MAX);
    assert_eq!(ended.len(), SLOTS);
    assert_eq!(table.in_flight(), 0);
}
