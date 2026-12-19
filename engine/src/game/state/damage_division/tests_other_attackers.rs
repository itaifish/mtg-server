use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::damage_division::TRAMPLE_NEEDS_LETHAL_DAMAGE;
use crate::game::state::tests_helper::{add_creature, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const TRAMPLER_POWER: i32 = 3;
const SHARED_BLOCKER_TOUGHNESS: i32 = 3;
const OTHER_ATTACKER_POWER: i32 = 2;
const SMALL_BLOCKER_TOUGHNESS: i32 = 1;

struct Board {
    trampler: ObjectId,
    shared: ObjectId,
    small: ObjectId,
}

fn attack(object_id: ObjectId) -> AttackerInfo {
    AttackerInfo {
        object_id,
        target: AttackTarget::Player(BOB.into()),
    }
}

fn block(object_id: ObjectId, blocking: ObjectId) -> BlockerInfo {
    BlockerInfo {
        object_id,
        blocking,
        removed: false,
    }
}

/// A 3/3 trampler is blocked by a 1/3 and a 1/1. The 1/3 also blocks a 2/2,
/// which assigns its 2 damage to it.
fn shared_blocker(state: &mut GameState) -> Board {
    let trampler = add_creature(state, ALICE, TRAMPLER_POWER, TRAMPLER_POWER);
    state
        .objects
        .get_mut(&trampler)
        .unwrap()
        .keywords
        .insert(Keyword::Trample, 1);
    let other = add_creature(state, ALICE, OTHER_ATTACKER_POWER, OTHER_ATTACKER_POWER);
    let shared = add_creature(state, BOB, 1, SHARED_BLOCKER_TOUGHNESS);
    let small = add_creature(state, BOB, 1, SMALL_BLOCKER_TOUGHNESS);
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.combat = Some(CombatState {
        attackers: vec![attack(trampler), attack(other)],
        blockers: vec![
            block(shared, trampler),
            block(small, trampler),
            block(shared, other),
        ],
        blockers_declared: true,
        ..Default::default()
    });
    Board {
        trampler,
        shared,
        small,
    }
}

// CR 510.1c, 702.19b: the 2 damage from the other attacker and 1 from the
// trampler are lethal for the 1/3, so 1 damage can go to Bob.
#[test]
fn a_division_counts_damage_other_attackers_assign() {
    let mut state = two_player_game();
    let board = shared_blocker(&mut state);
    let division = vec![
        SpellTarget::Object(board.shared),
        SpellTarget::Object(board.small),
        SpellTarget::Player(BOB.into()),
    ];

    assert_eq!(state.divide_combat_damage(board.trampler, division), Ok(()));
}

#[test]
fn a_division_still_needs_lethal_damage_on_every_blocker() {
    let mut state = two_player_game();
    let board = shared_blocker(&mut state);
    let division = vec![
        SpellTarget::Object(board.small),
        SpellTarget::Player(BOB.into()),
        SpellTarget::Player(BOB.into()),
    ];

    assert_eq!(
        state.divide_combat_damage(board.trampler, division),
        Err(TRAMPLE_NEEDS_LETHAL_DAMAGE)
    );
}
