use crate::engine::actions::cast::cost_to_cast;
use crate::engine::actions::legality::{castable_ways, fewest_effect_targets, legal_targets_from};
use crate::engine::legal_actions::{LegalAction, TargetRequirement};
use crate::game::card::ObjectId;
use crate::game::effect::target_requirements;
use crate::game::state::GameState;

use super::super::mana::ManaSource;
use super::targets;
use super::{Disagreement, Tally};

/// The cards the player could cast from the hand, the graveyard and exile
/// that the engine did not list.
fn unlisted_candidates(state: &GameState, player: &str, actions: &[LegalAction]) -> Vec<ObjectId> {
    let listed: Vec<ObjectId> = actions
        .iter()
        .filter_map(|action| match action {
            LegalAction::CastSpell { object_id, .. } => Some(*object_id),
            _ => None,
        })
        .collect();
    let zones = state.player_zones.get(player);
    zones
        .into_iter()
        .flat_map(|zones| zones.hand.iter().chain(zones.graveyard.iter()))
        .chain(state.exile.iter())
        .copied()
        .filter(|object_id| !listed.contains(object_id))
        .filter(|object_id| {
            castable_ways(state, player, *object_id).is_ok_and(|ways| !ways.is_empty())
        })
        .collect()
}

/// The targets of a spell that is not modal, each with the players and
/// objects the engine accepts for it, and the fewest of them it takes.
/// `None` for a modal spell or a spell with no targets.
fn spell_targets(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
) -> Option<(Vec<TargetRequirement>, Option<usize>)> {
    let definition = &state.objects.get(&object_id)?.definition;
    if definition.casting.modes.is_some() {
        return None;
    }
    let effect = definition.spell_effect.as_ref()?;
    let requirements: Vec<TargetRequirement> = target_requirements(effect)
        .into_iter()
        .map(|kinds| {
            let legal_targets = legal_targets_from(state, player, Some(object_id), &kinds);
            TargetRequirement {
                kinds,
                legal_targets,
                relation: None,
            }
        })
        .collect();
    if requirements.is_empty() {
        return None;
    }
    let fewest = fewest_effect_targets(effect, requirements.len());
    Some((requirements, fewest))
}

/// CR 601.2c: a spell with targets that the engine did not list is refused
/// with the fewest targets it takes. Force of Vigor takes up to two
/// targets, so the engine must list it when there is no artifact or
/// enchantment to target.
pub(super) fn check(
    state: &GameState,
    player: &str,
    actions: &[LegalAction],
    sources: impl FnOnce() -> Vec<ManaSource>,
    tally: &mut Tally,
) -> Vec<Disagreement> {
    let spells: Vec<(ObjectId, Vec<TargetRequirement>, Option<usize>)> =
        unlisted_candidates(state, player, actions)
            .into_iter()
            .filter_map(|object_id| {
                let (requirements, fewest) = spell_targets(state, player, object_id)?;
                Some((object_id, requirements, fewest))
            })
            .collect();
    if spells.is_empty() {
        return vec![];
    }
    let sources = sources();
    let mut found = vec![];
    for (object_id, requirements, fewest) in spells {
        let Some(cost) = castable_ways(state, player, object_id)
            .ok()
            .and_then(|ways| ways.first().copied())
            .and_then(|way| cost_to_cast(state, player, object_id, way))
        else {
            continue;
        };
        for way in targets::cast(
            state,
            player,
            object_id,
            (&requirements, fewest),
            &cost,
            &sources,
        ) {
            tally.unlisted_spells += 1;
            found.extend(way.unlisted_accepted());
        }
    }
    found
}
