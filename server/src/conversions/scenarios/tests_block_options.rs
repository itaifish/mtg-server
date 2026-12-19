use mtg_engine::engine::actions::combat::tests_support::{
    attack_and_move_to_blocks, block, declare_attackers_step, give_keyword, ALICE, BOB,
};
use mtg_engine::engine::actions::combat::{block_options, declare_blockers, BlockOption};
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::keyword::Keyword;
use mtg_engine::game::state::tests_helper::add_creature;
use mtg_engine::game::state::GameState;

use crate::conversions::legal_action_info;

const ONE_BLOCKER: usize = 1;
const MENACE_BLOCKERS: usize = 2;

fn options_in_legal_actions(state: &GameState) -> Vec<BlockOption> {
    for_player(state, BOB)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::DeclareBlockers { options } => Some(options),
            _ => None,
        })
        .expect("Bob can declare blockers")
}

fn blockers_of(options: &[BlockOption], attacker: ObjectId) -> Vec<ObjectId> {
    options
        .iter()
        .find(|option| option.attacker == attacker)
        .map(|option| option.blockers.clone())
        .unwrap_or_default()
}

#[test]
fn a_flyer_lists_only_the_blockers_with_flying_or_reach() {
    let mut state = declare_attackers_step();
    let flyer = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, flyer, Keyword::Flying);
    let ground = add_creature(&mut state, BOB, 2, 2);
    let reach = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, reach, Keyword::Reach);
    attack_and_move_to_blocks(&mut state, &[flyer]);

    let options = options_in_legal_actions(&state);

    assert_eq!(blockers_of(&options, flyer), vec![reach]);
    assert!(!blockers_of(&options, flyer).contains(&ground));
}

#[test]
fn a_tapped_creature_or_one_that_cant_block_is_not_listed() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let tapped = add_creature(&mut state, BOB, 2, 2);
    state.objects.get_mut(&tapped).unwrap().tapped = true;
    let cant_block = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, cant_block, Keyword::CantBlock);
    let able = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);

    let options = block_options(&state, BOB);

    assert_eq!(blockers_of(&options, attacker), vec![able]);
}

#[test]
fn a_creature_that_blocks_only_flyers_is_listed_for_the_flyer_alone() {
    let mut state = declare_attackers_step();
    let flyer = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, flyer, Keyword::Flying);
    let walker = add_creature(&mut state, ALICE, 2, 2);
    let picky = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, picky, Keyword::CanBlockOnlyFlyers);
    give_keyword(&mut state, picky, Keyword::Reach);
    attack_and_move_to_blocks(&mut state, &[flyer, walker]);

    let options = block_options(&state, BOB);

    assert_eq!(blockers_of(&options, flyer), vec![picky]);
    assert_eq!(blockers_of(&options, walker), Vec::<ObjectId>::new());
}

#[test]
fn menace_asks_for_two_blockers() {
    let mut state = declare_attackers_step();
    let menace = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, menace, Keyword::Menace);
    let plain = add_creature(&mut state, ALICE, 2, 2);
    add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[menace, plain]);

    let options = block_options(&state, BOB);
    let minimum = |attacker: ObjectId| {
        options
            .iter()
            .find(|option| option.attacker == attacker)
            .map(|option| option.minimum_blockers)
    };

    assert_eq!(minimum(menace), Some(MENACE_BLOCKERS));
    assert_eq!(minimum(plain), Some(ONE_BLOCKER));
}

#[test]
fn every_listed_blocker_is_accepted_alone() {
    let mut state = declare_attackers_step();
    let flyer = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, flyer, Keyword::Flying);
    let walker = add_creature(&mut state, ALICE, 2, 2);
    let reach = add_creature(&mut state, BOB, 2, 2);
    give_keyword(&mut state, reach, Keyword::Reach);
    add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[flyer, walker]);

    for option in block_options(&state, BOB) {
        for blocker in option.blockers {
            let mut trial = state.clone();
            let result = declare_blockers(&mut trial, BOB, vec![block(blocker, option.attacker)]);
            assert!(result.is_ok(), "{blocker} blocking {}", option.attacker);
        }
    }
}

#[test]
fn the_api_action_carries_the_options() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let blocker = add_creature(&mut state, BOB, 2, 2);
    attack_and_move_to_blocks(&mut state, &[attacker]);
    let options = options_in_legal_actions(&state);

    let info = legal_action_info(LegalAction::DeclareBlockers { options }, &state);

    let listed = info.block_options.expect("block options");
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].attacker_id, attacker as i64);
    assert_eq!(listed[0].blocker_ids, vec![blocker as i64]);
    assert_eq!(listed[0].minimum_blockers, ONE_BLOCKER as i32);
}
