use crate::engine::actions::tests_support::{ALICE, BOB};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::{add_creature, two_player_game};
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, CombatState, GameState};

const TRAMPLE_POWER: i32 = 3;
const BLOCKER_POWER: i32 = 1;
const BLOCKER_TOUGHNESS: [i32; 2] = [1, 2];

/// Alice's 3 power trampler is blocked by a 1/1 and a 2/2, so lethal
/// damage to both blockers takes all 3 damage.
pub(crate) fn waiting_for_a_trample_division() -> GameState {
    let mut state = two_player_game();
    let attacker = add_creature(&mut state, ALICE, TRAMPLE_POWER, TRAMPLE_POWER);
    state
        .objects
        .get_mut(&attacker)
        .unwrap()
        .keywords
        .insert(Keyword::Trample, 1);
    let blockers =
        BLOCKER_TOUGHNESS.map(|toughness| add_creature(&mut state, BOB, BLOCKER_POWER, toughness));
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        blockers: blockers
            .iter()
            .map(|&object_id| BlockerInfo {
                object_id,
                blocking: attacker,
                removed: false,
            })
            .collect(),
        blockers_declared: true,
        ..Default::default()
    });
    state.phase = Phase::Combat(CombatStep::CombatDamage);
    state.deal_combat_damage();
    state
}
