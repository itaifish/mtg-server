use crate::game::card::{CardDefinition, CardInstance, ObjectId, PlayerId};
use crate::game::effect::{
    target_requirements, Effect, PlayerSpec, TargetSpec, TokenSource, Value,
};
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::etb::enter_battlefield;
use super::legality::{illegal, is_legal_target, OBJECT_NOT_FOUND};
use super::selector::{condition_holds, select};
use super::ActionError;

const STACK_EMPTY: &str = "stack is empty";
const TOKEN_COPY: &str = "a token that is a copy";

/// What a resolving spell or ability knows about itself.
struct Resolution<'a> {
    controller: &'a str,
    source_id: ObjectId,
    /// By target index. `None` for a target that is no longer legal.
    targets: Vec<Option<SpellTarget>>,
    x: u32,
}

/// CR 608
pub(super) fn resolve_top_of_stack(state: &mut GameState) -> Result<(), ActionError> {
    let entry = state.stack.pop().ok_or_else(|| illegal(STACK_EMPTY))?;

    match &entry.kind {
        StackEntryKind::Spell { object_id } => resolve_spell(state, &entry, *object_id),
        StackEntryKind::Ability { effect, .. } => resolve_stack_effect(state, effect, &entry),
    }
}

fn resolve_spell(
    state: &mut GameState,
    entry: &StackEntry,
    object_id: ObjectId,
) -> Result<(), ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    let is_permanent = card.definition.card_types.iter().any(|t| t.is_permanent());
    let spell_effect = card.definition.spell_effect.clone();

    // CR 608.3
    if is_permanent {
        enter_battlefield(state, object_id)?;
        return Ok(());
    }

    if let Some(effect) = spell_effect {
        resolve_stack_effect(state, &effect, entry)?;
    }
    // CR 608.2n
    state.send_to_graveyard(object_id);
    Ok(())
}

/// CR 608.2b: a spell or ability whose targets are all illegal does not
/// resolve. Otherwise it does nothing to an illegal target.
fn resolve_stack_effect(
    state: &mut GameState,
    effect: &Effect,
    entry: &StackEntry,
) -> Result<(), ActionError> {
    let requirements = target_requirements(effect);
    let targets: Vec<Option<SpellTarget>> = entry
        .targets
        .iter()
        .enumerate()
        .map(|(index, target)| {
            let kinds = requirements.get(index)?;
            is_legal_target(state, &entry.controller, kinds, target).then(|| target.clone())
        })
        .collect();

    let all_targets_illegal = !targets.is_empty() && targets.iter().all(Option::is_none);
    if all_targets_illegal {
        return Ok(());
    }

    let resolution = Resolution {
        controller: &entry.controller,
        source_id: entry.source_id(),
        targets,
        x: entry.x,
    };
    resolve_effect(state, effect, &resolution)
}

fn resolve_effect(
    state: &mut GameState,
    effect: &Effect,
    resolution: &Resolution,
) -> Result<(), ActionError> {
    match effect {
        Effect::DealDamage { amount, target } => {
            let amount = eval_value(state, amount, resolution)?;
            for target in referenced_targets(state, target, resolution)? {
                state.deal_damage(resolution.source_id, damage_target(target), amount, false);
            }
        }
        Effect::GainLife { amount, player } => {
            let amount = eval_value(state, amount, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                state.gain_life(&player_id, amount);
            }
        }
        Effect::LoseLife { amount, player } => {
            let amount = eval_value(state, amount, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                state.lose_life(&player_id, amount);
            }
        }
        Effect::DrawCards { count, player } => {
            let count = eval_value(state, count, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                for _ in 0..count {
                    state.draw_card(&player_id);
                }
            }
        }
        Effect::Mill { count, player } => {
            let count = eval_value(state, count, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                mill(state, &player_id, count);
            }
        }
        Effect::AddMana {
            mana_type,
            amount,
            player,
        } => {
            let amount = eval_value(state, amount, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                state.add_mana(&player_id, *mana_type, amount);
            }
        }
        Effect::GainEnergy { amount, player } => {
            let amount = eval_value(state, amount, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                state.gain_energy(&player_id, amount);
            }
        }
        Effect::CreateToken {
            token,
            count,
            player,
        } => {
            let count = eval_value(state, count, resolution)?;
            for player_id in referenced_players(state, player, resolution) {
                for _ in 0..count {
                    create_token(state, &player_id, token)?;
                }
            }
        }
        // CR 701.8a
        // CR 702.12b: a permanent with indestructible cannot be destroyed.
        Effect::Destroy { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                let can_be_destroyed = permanent(state, object_id)
                    .is_some_and(|card| !card.has_keyword(&Keyword::Indestructible));
                if can_be_destroyed {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        // CR 701.13a
        Effect::Exile { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                if state.find_zone(object_id).is_some() {
                    state.move_object(object_id, ZoneType::Exile);
                }
            }
        }
        Effect::Bounce { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                if state.find_zone(object_id).is_some() {
                    state.move_object(object_id, ZoneType::Hand);
                }
            }
        }
        // CR 701.26a
        Effect::Tap { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.tapped = true;
                }
            }
        }
        // CR 701.26b
        Effect::Untap { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.tapped = false;
                }
            }
        }
        Effect::AddCounters {
            target,
            counter,
            count,
        } => {
            let count = eval_value(state, count, resolution)?;
            for object_id in referenced_objects(state, target, resolution)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.add_counters(counter.clone(), count);
                }
            }
        }
        Effect::RemoveCounters {
            target,
            counter,
            count,
        } => {
            let count = eval_value(state, count, resolution)?;
            for object_id in referenced_objects(state, target, resolution)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.remove_counters(counter, count);
                }
            }
        }
        // CR 701.6a
        Effect::Counter { target } => {
            for object_id in referenced_objects(state, target, resolution)? {
                if state.stack.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        Effect::Sequence(effects) => {
            for child in effects {
                resolve_effect(state, child, resolution)?;
            }
        }
        Effect::Conditional {
            condition,
            then_effect,
            else_effect,
        } => {
            if condition_holds(state, condition, resolution.controller)? {
                resolve_effect(state, then_effect, resolution)?;
            } else if let Some(child) = else_effect {
                resolve_effect(state, child, resolution)?;
            }
        }
        // Discard and Choose need a choice from a player in the middle of a
        // resolution. ModifyPowerToughness needs effects that end at end of
        // turn. ForEach has no way to name the object of each pass.
        Effect::Discard { .. }
        | Effect::ModifyPowerToughness { .. }
        | Effect::ForEach { .. }
        | Effect::Choose { .. }
        | Effect::Custom { .. } => {
            return Err(ActionError::Unimplemented(effect.name().into()));
        }
    }
    Ok(())
}

/// CR 701.17a
fn mill(state: &mut GameState, player_id: &str, count: u32) {
    for _ in 0..count {
        let top = state
            .player_zones
            .get(player_id)
            .and_then(|zones| zones.library.last().copied());
        let Some(top) = top else {
            return;
        };
        state.send_to_graveyard(top);
    }
}

/// CR 111.2: the player who creates a token is its owner.
fn create_token(
    state: &mut GameState,
    owner: &str,
    source: &TokenSource,
) -> Result<(), ActionError> {
    let definition: CardDefinition = match source {
        TokenSource::Defined(token) => token.clone().into(),
        TokenSource::CopyOf(_) => return Err(ActionError::Unimplemented(TOKEN_COPY.into())),
    };

    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    enter_battlefield(state, id)?;
    Ok(())
}

fn eval_value(
    state: &GameState,
    value: &Value,
    resolution: &Resolution,
) -> Result<u32, ActionError> {
    Ok(match value {
        Value::Constant(amount) => *amount,
        Value::XValue => resolution.x,
        Value::Count(selector) => {
            let count = select(state, selector, resolution.controller)?.len();
            u32::try_from(count).unwrap_or(u32::MAX)
        }
    })
}

fn referenced_targets(
    state: &GameState,
    spec: &TargetSpec,
    resolution: &Resolution,
) -> Result<Vec<SpellTarget>, ActionError> {
    Ok(match spec {
        TargetSpec::Chosen { index, .. } => resolution
            .targets
            .get(*index)
            .cloned()
            .flatten()
            .into_iter()
            .collect(),
        TargetSpec::Source => vec![SpellTarget::Object(resolution.source_id)],
        TargetSpec::Each(selector) => select(state, selector, resolution.controller)?,
    })
}

fn referenced_objects(
    state: &GameState,
    spec: &TargetSpec,
    resolution: &Resolution,
) -> Result<Vec<ObjectId>, ActionError> {
    Ok(referenced_targets(state, spec, resolution)?
        .into_iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(object_id),
            SpellTarget::Player(_) => None,
        })
        .collect())
}

fn referenced_players(
    state: &GameState,
    spec: &PlayerSpec,
    resolution: &Resolution,
) -> Vec<PlayerId> {
    match spec {
        PlayerSpec::Controller => vec![resolution.controller.to_string()],
        PlayerSpec::TargetPlayer(index) => match resolution.targets.get(*index) {
            Some(Some(SpellTarget::Player(player_id))) => vec![player_id.clone()],
            _ => vec![],
        },
        PlayerSpec::Opponent => state
            .living_turn_order
            .iter()
            .filter(|player_id| player_id.as_str() != resolution.controller)
            .cloned()
            .collect(),
        PlayerSpec::Each => state.living_turn_order.clone(),
    }
}

fn damage_target(target: SpellTarget) -> DamageTarget {
    match target {
        SpellTarget::Player(player_id) => DamageTarget::Player(player_id),
        SpellTarget::Object(object_id) => DamageTarget::Object(object_id),
    }
}

fn permanent(state: &GameState, object_id: ObjectId) -> Option<&CardInstance> {
    state
        .battlefield
        .contains(&object_id)
        .then(|| state.objects.get(&object_id))
        .flatten()
}

fn permanent_mut(state: &mut GameState, object_id: ObjectId) -> Option<&mut CardInstance> {
    state
        .battlefield
        .contains(&object_id)
        .then(|| state.objects.get_mut(&object_id))
        .flatten()
}
