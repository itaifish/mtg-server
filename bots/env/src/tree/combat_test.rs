//! A declaration that may stop is completable without a search, however
//! many creatures are in combat.

use std::cell::RefCell;

use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::vocab::Seat;
use mtg_engine::engine::legal_actions::{for_player, BlockOption};
use mtg_engine::game::card::ObjectId;
use mtg_engine::soak::{Deck, Matchup};

use super::{AttackBuild, BlockBuild};
use crate::config::EnvConfig;
use crate::env::Env;
use crate::handles::SeatHandles;
use crate::presets::preset_lists;
use crate::seats::Seats;
use crate::tree::{completable, Build, Ctx, Memo};

const SEED: u64 = 3;
const CREATURES: ObjectId = 40;
/// One search node: a search would spend it on the first expansion and
/// then fail to name the creatures, which are not in the game.
const ONE_NODE: u32 = 1;

fn every_pair() -> Vec<BlockOption> {
    (0..CREATURES)
        .map(|attacker| BlockOption {
            attacker,
            blockers: (CREATURES..2 * CREATURES).collect(),
            minimum_blockers: 1,
        })
        .collect()
}

fn completable_with_one_node(build: Build) -> (bool, u32) {
    let env = Env::new(
        &preset_lists(Matchup {
            first: Deck::RubyStorm,
            second: Deck::RubyStorm,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts");
    let state = env.state().clone();
    let seats = Seats::new(&state).expect("both seats are in the game");
    let handles = SeatHandles::default();
    let memo = RefCell::new(Memo::default());
    let ctx = Ctx::new(
        &state,
        &seats,
        Seat::Play,
        &handles,
        Tables::embedded(),
        (ONE_NODE, &memo),
        for_player(&state, seats.id(Seat::Play)),
    );
    let accepted = completable(&ctx, &build).expect("no search runs");
    (accepted, ctx.budget.spent(ONE_NODE))
}

#[test]
fn a_legal_declaration_of_blockers_is_completable_without_a_search() {
    let build = Build::Block(BlockBuild::new(every_pair()));
    assert_eq!(completable_with_one_node(build), (true, 0));
}

#[test]
fn a_declaration_of_attackers_that_may_pass_is_completable_without_a_search() {
    let attackers = (0..CREATURES).collect();
    let build = Build::Attack(AttackBuild::new(attackers, vec![], true));
    assert_eq!(completable_with_one_node(build), (true, 0));
}
