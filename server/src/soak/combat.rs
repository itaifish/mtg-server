use rand::seq::SliceRandom;
use rand::Rng;

use crate::engine::actions::combat::{declare_attackers, declare_blockers, required_attackers};
use crate::engine::actions::ActionError;
use crate::game::card::ObjectId;
use crate::game::state::{AttackTarget, AttackerInfo, BlockerInfo, GameState};
use crate::store::action::GameAction;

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

/// CR 509.1a: only an untapped creature can block.
fn nothing_can_block(state: &GameState, attacking_player: &str) -> bool {
    !state.battlefield.iter().any(|id| {
        state.objects[id].controller() != attacking_player
            && !state.objects[id].tapped
            && state
                .effective_card(*id)
                .is_some_and(|card| card.is_creature())
    })
}

/// Declares attackers and returns how many attack, with the declaration
/// that was applied. The engine listed the declaration, so declaring no
/// attackers must succeed. With `press`, every creature attacks when no
/// creature can block.
pub(crate) fn attack(
    rng: &mut impl Rng,
    state: &mut GameState,
    player: &str,
    targets: &[AttackTarget],
    press: bool,
) -> Result<(usize, GameAction), ActionError> {
    let everything =
        rng.gen_bool(ATTACK_WITH_EVERYTHING) || (press && nothing_can_block(state, player));
    let mut attackers: Vec<AttackerInfo> = vec![];
    let required = required_attackers(state, player);
    for object_id in untapped_creatures(state, player) {
        let Some(target) = targets.choose(rng).cloned() else {
            break;
        };
        let attacker = AttackerInfo { object_id, target };
        // CR 508.1d: a creature that attacks each combat if able attacks.
        if required.contains(&object_id) {
            attackers.push(attacker);
            continue;
        }
        let mut alone = forced(&required, targets);
        alone.push(attacker.clone());
        let can_attack = succeeds(state, |trial| declare_attackers(trial, player, alone));
        if can_attack && (everything || rng.gen_bool(ATTACK_CHANCE)) {
            attackers.push(attacker);
        }
    }
    let fallback = forced(&required, targets);
    commit_first(
        state,
        player,
        attackers.len(),
        GameAction::DeclareAttackers { attackers },
        GameAction::DeclareAttackers {
            attackers: fallback,
        },
    )
}

/// The declaration that holds only the creatures that must attack.
fn forced(required: &[ObjectId], targets: &[AttackTarget]) -> Vec<AttackerInfo> {
    let Some(target) = targets.first() else {
        return vec![];
    };
    required
        .iter()
        .map(|object_id| AttackerInfo {
            object_id: *object_id,
            target: target.clone(),
        })
        .collect()
}

/// Applies `chosen` when the engine accepts it, and `fallback` otherwise.
fn commit_first(
    state: &mut GameState,
    player: &str,
    count: usize,
    chosen: GameAction,
    fallback: GameAction,
) -> Result<(usize, GameAction), ActionError> {
    let mut trial = state.clone();
    if chosen.apply(&mut trial, player).is_ok() {
        *state = trial;
        return Ok((count, chosen));
    }
    fallback.apply(state, player)?;
    Ok((0, fallback))
}

/// Declares random blocks and returns how many creatures block, with the
/// declaration that was applied. Declaring no blockers must succeed.
pub(crate) fn block(
    rng: &mut impl Rng,
    state: &mut GameState,
    player: &str,
) -> Result<(usize, GameAction), ActionError> {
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
            removed: false,
        };
        let can_block = succeeds(state, |trial| {
            declare_blockers(trial, player, vec![blocker.clone()])
        });
        if can_block && rng.gen_bool(BLOCK_CHANCE) {
            blockers.push(blocker);
        }
    }
    commit_first(
        state,
        player,
        blockers.len(),
        GameAction::DeclareBlockers { blockers },
        GameAction::DeclareBlockers { blockers: vec![] },
    )
}
