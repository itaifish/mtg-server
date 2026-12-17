use std::collections::BTreeSet;

use crate::engine::actions::legality::legal_targets_from;
use crate::game::card::ObjectId;
use crate::game::casting::{Mode, ModeEffect};
use crate::game::effect::{target_requirements, TargetKind};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::mana::ManaSource;

/// CR 601.2b-c: the bot pays before it casts and picks a modal spell's
/// targets during the cast, so a Treasure sacrificed for mana can be the
/// last legal target of a mode.
pub(super) fn protect_modal_targets(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    sources: Vec<ManaSource>,
) -> Vec<ManaSource> {
    let Some(modes) = state
        .objects
        .get(&object_id)
        .and_then(|card| card.definition.casting.modes.as_ref())
    else {
        return sources;
    };
    let source_ids: BTreeSet<ObjectId> = sources.iter().map(|source| source.object_id).collect();
    let needs: Vec<Vec<ObjectId>> = modes
        .options
        .iter()
        .filter_map(|mode| sources_a_mode_needs(state, player, object_id, mode, &source_ids))
        .collect();
    let safe_modes = needs.iter().filter(|needed| needed.is_empty()).count();
    if safe_modes >= usize::try_from(modes.min).unwrap_or(usize::MAX) {
        return sources;
    }
    let protected: BTreeSet<ObjectId> = needs.into_iter().flatten().collect();
    sources
        .into_iter()
        .filter(|source| !protected.contains(&source.object_id))
        .collect()
}

enum TargetNeed {
    NoTarget,
    Nothing,
    Keep(ObjectId),
}

fn sources_a_mode_needs(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    mode: &Mode,
    source_ids: &BTreeSet<ObjectId>,
) -> Option<Vec<ObjectId>> {
    let effect = match &mode.effect {
        ModeEffect::Fixed(effect) | ModeEffect::PerTarget { effect, .. } => effect,
    };
    let mut needed = vec![];
    for kinds in target_requirements(effect) {
        match target_need(state, player, object_id, &kinds, source_ids) {
            TargetNeed::NoTarget => return None,
            TargetNeed::Nothing => {}
            TargetNeed::Keep(source) => needed.push(source),
        }
    }
    Some(needed)
}

fn target_need(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    kinds: &[TargetKind],
    source_ids: &BTreeSet<ObjectId>,
) -> TargetNeed {
    let targets = legal_targets_from(state, player, Some(object_id), kinds);
    let all_sources = targets
        .iter()
        .all(|target| matches!(target, SpellTarget::Object(id) if source_ids.contains(id)));
    match targets.first() {
        None => TargetNeed::NoTarget,
        Some(SpellTarget::Object(id)) if all_sources => TargetNeed::Keep(*id),
        Some(_) => TargetNeed::Nothing,
    }
}
