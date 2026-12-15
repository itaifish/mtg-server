use rand::seq::SliceRandom;
use rand::Rng;

use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, GameState};

/// The chance that the bot attacks with every creature that can attack
/// rather than a random subset.
const ATTACK_WITH_EVERYTHING: f64 = 0.5;
const ATTACK_CHANCE: f64 = 0.5;
const BLOCK_CHANCE: f64 = 0.5;

fn untapped_creatures(state: &GameState, player: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            state.objects[id].controller() == player
                && !state.objects[id].tapped
                && state
                    .effective_card(*id)
                    .is_some_and(|card| card.is_creature())
        })
        .collect()
}

fn succeeds(
    state: &GameState,
    action: impl FnOnce(&mut GameState) -> Result<(), ActionError>,
) -> bool {
    let mut trial = state.clone();
    action(&mut trial).is_ok()
}

/// Declares attackers and returns how many attack. The engine listed the
/// declaration, so declaring no attackers must succeed.
pub(crate) fn attack(
    rng: &mut impl Rng,
    state: &mut GameState,
    player: &str,
    targets: &[AttackTarget],
) -> Result<usize, ActionError> {
    let everything = rng.gen_bool(ATTACK_WITH_EVERYTHING);
    let mut attackers: Vec<AttackerInfo> = vec![];
    for object_id in untapped_creatures(state, player) {
        let Some(target) = targets.choose(rng).cloned() else {
            break;
        };
        let attacker = AttackerInfo { object_id, target };
        let can_attack = succeeds(state, |trial| {
            declare_attackers(trial, player, vec![attacker.clone()])
        });
        if can_attack && (everything || rng.gen_bool(ATTACK_CHANCE)) {
            attackers.push(attacker);
        }
    }
    let count = attackers.len();
    let mut trial = state.clone();
    if declare_attackers(&mut trial, player, attackers).is_ok() {
        *state = trial;
        return Ok(count);
    }
    declare_attackers(state, player, vec![]).map(|()| 0)
}

/// Declares random blocks and returns how many creatures block. Declaring
/// no blockers must succeed.
pub(crate) fn block(
    rng: &mut impl Rng,
    state: &mut GameState,
    player: &str,
) -> Result<usize, ActionError> {
    let attackers: Vec<ObjectId> = state
        .combat
        .as_ref()
        .map(|combat| combat.attackers.iter().map(|info| info.object_id).collect())
        .unwrap_or_default();
    let mut blockers: Vec<BlockerInfo> = vec![];
    for object_id in untapped_creatures(state, player) {
        let Some(blocking) = attackers.choose(rng).copied() else {
            break;
        };
        let blocker = BlockerInfo {
            object_id,
            blocking,
        };
        let can_block = succeeds(state, |trial| {
            declare_blockers(trial, player, vec![blocker.clone()])
        });
        if can_block && rng.gen_bool(BLOCK_CHANCE) {
            blockers.push(blocker);
        }
    }
    let count = blockers.len();
    let mut trial = state.clone();
    if declare_blockers(&mut trial, player, blockers).is_ok() {
        *state = trial;
        return Ok(count);
    }
    declare_blockers(state, player, vec![]).map(|()| 0)
}
