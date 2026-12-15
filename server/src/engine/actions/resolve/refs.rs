use crate::game::card::{CardInstance, ObjectId, PlayerId};
use crate::game::effect::{PlayerSpec, TargetSpec, Value};
use crate::game::event::DamageTarget;
use crate::game::stack::SpellTarget;
use crate::game::state::{GameState, ResolutionContext};

use super::super::selector::select;
use super::super::ActionError;
use super::extended;

pub(super) fn eval_value(
    state: &GameState,
    value: &Value,
    context: &ResolutionContext,
) -> Result<u32, ActionError> {
    Ok(match value {
        Value::Constant(amount) => *amount,
        Value::XValue => context.x,
        Value::Count(selector) => {
            let count = select(state, selector, &context.controller)?.len();
            u32::try_from(count).unwrap_or(u32::MAX)
        }
        Value::Extended(value) => extended::eval(state, value, context)?,
    })
}

pub(super) fn referenced_targets(
    state: &GameState,
    spec: &TargetSpec,
    context: &ResolutionContext,
) -> Result<Vec<SpellTarget>, ActionError> {
    Ok(match spec {
        TargetSpec::Chosen { index, .. } => context
            .targets
            .get(*index)
            .cloned()
            .flatten()
            .into_iter()
            .collect(),
        TargetSpec::Source => vec![SpellTarget::Object(context.source_id)],
        TargetSpec::Each(selector) => select(state, selector, &context.controller)?,
    })
}

pub(super) fn referenced_objects(
    state: &GameState,
    spec: &TargetSpec,
    context: &ResolutionContext,
) -> Result<Vec<ObjectId>, ActionError> {
    Ok(referenced_targets(state, spec, context)?
        .into_iter()
        .filter_map(target_object)
        .collect())
}

pub(super) fn target_object(target: SpellTarget) -> Option<ObjectId> {
    match target {
        SpellTarget::Object(object_id) => Some(object_id),
        SpellTarget::Player(_) => None,
    }
}

pub(super) fn referenced_players(
    state: &GameState,
    spec: &PlayerSpec,
    context: &ResolutionContext,
) -> Vec<PlayerId> {
    match spec {
        PlayerSpec::Controller => vec![context.controller.to_string()],
        PlayerSpec::TargetPlayer(index) => match context.targets.get(*index) {
            Some(Some(SpellTarget::Player(player_id))) => vec![player_id.clone()],
            _ => vec![],
        },
        PlayerSpec::Opponent => state
            .living_turn_order
            .iter()
            .filter(|player_id| player_id.as_str() != context.controller)
            .cloned()
            .collect(),
        PlayerSpec::Each => state.living_turn_order.clone(),
    }
}

/// The first player `player` names, or the controller when it names none.
pub(super) fn search_player(
    state: &GameState,
    player: &PlayerSpec,
    context: &ResolutionContext,
) -> PlayerId {
    referenced_players(state, player, context)
        .into_iter()
        .next()
        .unwrap_or_else(|| context.controller.clone())
}

pub(super) fn damage_target(target: SpellTarget) -> DamageTarget {
    match target {
        SpellTarget::Player(player_id) => DamageTarget::Player(player_id),
        SpellTarget::Object(object_id) => DamageTarget::Object(object_id),
    }
}

pub(super) fn permanent(state: &GameState, object_id: ObjectId) -> Option<&CardInstance> {
    state
        .battlefield
        .contains(&object_id)
        .then(|| state.objects.get(&object_id))
        .flatten()
}

pub(super) fn permanent_mut(
    state: &mut GameState,
    object_id: ObjectId,
) -> Option<&mut CardInstance> {
    state
        .battlefield
        .contains(&object_id)
        .then(|| state.objects.get_mut(&object_id))
        .flatten()
}
