use super::blockers::may_block;
use super::{check_actions, Tally};
use crate::engine::actions::combat::{block_options, declare_attackers};
use crate::engine::legal_actions::LegalAction;
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn give(state: &mut GameState, object_id: ObjectId, keyword: Keyword) {
    state
        .objects
        .get_mut(&object_id)
        .unwrap()
        .keywords
        .insert(keyword, 1);
}

fn attacking_bob(object_id: ObjectId) -> AttackerInfo {
    AttackerInfo {
        object_id,
        target: AttackTarget::Player(BOB.into()),
    }
}

/// Alice attacks Bob with `attackers`, and the game moves to blocks.
fn attack(state: &mut GameState, attackers: &[ObjectId]) {
    let declared = attackers.iter().copied().map(attacking_bob).collect();
    declare_attackers(state, ALICE, declared).unwrap();
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
}

struct Combat {
    state: GameState,
    flyer: ObjectId,
    menace: ObjectId,
    ground: ObjectId,
    reach: ObjectId,
    tapped: ObjectId,
}

/// Alice attacks with a flyer and a creature with menace. Bob has a
/// ground creature, a creature with reach and a tapped creature.
fn combat() -> Combat {
    let mut state = two_player_game();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let flyer = add_creature(&mut state, ALICE, 2, 2);
    give(&mut state, flyer, Keyword::Flying);
    let menace = add_creature(&mut state, ALICE, 3, 3);
    give(&mut state, menace, Keyword::Menace);
    let ground = add_creature(&mut state, BOB, 2, 2);
    let reach = add_creature(&mut state, BOB, 1, 4);
    give(&mut state, reach, Keyword::Reach);
    let tapped = add_creature(&mut state, BOB, 5, 5);
    attack(&mut state, &[flyer, menace]);
    state.objects.get_mut(&tapped).unwrap().tapped = true;
    Combat {
        state,
        flyer,
        menace,
        ground,
        reach,
        tapped,
    }
}

#[test]
fn the_blocking_rules_follow_flying_reach_and_tapped_blockers() {
    let Combat {
        state,
        flyer,
        ground,
        reach,
        tapped,
        ..
    } = combat();
    let attacker = attacking_bob(flyer);

    assert!(!may_block(&state, BOB, ground, &attacker));
    assert!(may_block(&state, BOB, reach, &attacker));
    assert!(!may_block(&state, BOB, tapped, &attacker));
    assert!(!may_block(&state, ALICE, reach, &attacker));
}

#[test]
fn the_check_finds_the_engine_in_line_with_the_blocking_rules() {
    let Combat { state, menace, .. } = combat();
    let mut tally = Tally::default();

    let options = block_options(&state, BOB);
    let found = check_actions(
        &state,
        BOB,
        &[LegalAction::DeclareBlockers { options }],
        &mut tally,
    );

    assert_eq!(found, vec![]);
    assert_eq!(tally.block_declarations, 1);
    let attackers = state.combat.as_ref().unwrap().attackers.len();
    let candidates = state.objects.len() + 1;
    assert_eq!(tally.blocks, u64::try_from(attackers * candidates).unwrap());
    assert!(state.minimum_blockers(menace) > 1);
}
