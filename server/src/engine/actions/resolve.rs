use crate::game::card::{CardDefinition, CardInstance, ObjectId, PlayerId};
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::{
    target_requirements, Effect, PlayerSpec, TargetSpec, TokenSource, Value,
};
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::choice::discard_decision;
use super::etb::{enter_battlefield_resuming, Entry};
use super::legality::{illegal, is_legal_target, OBJECT_NOT_FOUND};
use super::selector::{condition_holds, select};
use super::ActionError;

mod extended;

const STACK_EMPTY: &str = "stack is empty";
const TOKEN_COPY: &str = "a token that is a copy";

/// CR 608
pub(super) fn resolve_top_of_stack(state: &mut GameState) -> Result<(), ActionError> {
    let entry = state.stack.pop().ok_or_else(|| illegal(STACK_EMPTY))?;

    let context = ResolutionContext {
        controller: entry.controller.clone(),
        source_id: entry.source_id(),
        targets: vec![],
        x: entry.x,
    };

    match &entry.kind {
        StackEntryKind::Spell { object_id } => {
            let card = state
                .objects
                .get(object_id)
                .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
            let is_permanent = card.definition.card_types.iter().any(|t| t.is_permanent());
            // CR 601.2b, 601.2c: a spell that was cast resolves with the
            // modes and the X it was cast with.
            let spell_effect = state
                .cast_record(*object_id)
                .and_then(|record| record.effect.clone())
                .or_else(|| card.definition.spell_effect.clone());

            // CR 608.3
            if is_permanent {
                let resume = Continuation::effects(context, vec![], ResolutionCompletion::Nothing);
                enter_battlefield_resuming(state, *object_id, Some(resume))?;
                return Ok(());
            }

            let mut context = context;
            let mut work = vec![];
            if let Some(effect) = spell_effect {
                if let Some(targets) = resolution_targets(state, &entry, &effect) {
                    context.targets = targets;
                    work.push(effect);
                }
            }
            run_work(
                state,
                &context,
                &mut work,
                &ResolutionCompletion::SendToGraveyard(*object_id),
            )
        }
        StackEntryKind::Ability { effect, .. } => {
            let mut context = context;
            let mut work = vec![];
            if let Some(targets) = resolution_targets(state, &entry, effect) {
                context.targets = targets;
                work.push(effect.clone());
            }
            run_work(state, &context, &mut work, &ResolutionCompletion::Nothing)
        }
    }
}

/// CR 608.2b: a spell or ability whose targets are all illegal does not
/// resolve. Otherwise a target that is no longer legal is `None` while the
/// rest of the effect still applies.
fn resolution_targets(
    state: &GameState,
    entry: &StackEntry,
    effect: &Effect,
) -> Option<Vec<Option<SpellTarget>>> {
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
    (!all_targets_illegal).then_some(targets)
}

/// Resumes a resolution saved in a continuation. `remaining` is a stack, so
/// the last effect resolves next.
pub(super) fn resume_resolution(
    state: &mut GameState,
    continuation: Continuation,
) -> Result<(), ActionError> {
    let Continuation {
        context,
        mut remaining,
        completion,
        ..
    } = continuation;
    run_work(state, &context, &mut remaining, &completion)
}

fn run_work(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    while state.pending_decision.is_none() {
        let Some(effect) = work.pop() else {
            complete_resolution(state, completion);
            return Ok(());
        };
        resolve_effect(state, &effect, context, work, completion)?;
    }
    Ok(())
}

fn complete_resolution(state: &mut GameState, completion: &ResolutionCompletion) {
    if let ResolutionCompletion::SendToGraveyard(object_id) = completion {
        state.send_to_graveyard(*object_id);
    }
}

fn resolve_effect(
    state: &mut GameState,
    effect: &Effect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        Effect::DealDamage { amount, target } => {
            let amount = eval_value(state, amount, context)?;
            for target in referenced_targets(state, target, context)? {
                state.deal_damage(context.source_id, damage_target(target), amount, false);
            }
        }
        Effect::GainLife { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.gain_life(&player_id, amount);
            }
        }
        Effect::LoseLife { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.lose_life(&player_id, amount);
            }
        }
        Effect::DrawCards { count, player } => {
            let count = eval_value(state, count, context)?;
            for player_id in referenced_players(state, player, context) {
                for _ in 0..count {
                    state.draw_card(&player_id);
                }
            }
        }
        Effect::Discard { count, player } => {
            start_discard(state, count, player, context, work, completion)?;
        }
        Effect::Mill { count, player } => {
            let count = eval_value(state, count, context)?;
            for player_id in referenced_players(state, player, context) {
                mill(state, &player_id, count);
            }
        }
        Effect::AddMana {
            mana_type,
            amount,
            player,
        } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.add_mana(&player_id, *mana_type, amount);
            }
        }
        Effect::GainEnergy { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                state.gain_energy(&player_id, amount);
            }
        }
        Effect::CreateToken {
            token,
            count,
            player,
        } => {
            let count = eval_value(state, count, context)?;
            for player_id in referenced_players(state, player, context) {
                for _ in 0..count {
                    let resume =
                        Continuation::effects(context.clone(), work.clone(), completion.clone());
                    if create_token(state, &player_id, token, Some(resume))? == Entry::AwaitsChoice
                    {
                        return Ok(());
                    }
                }
            }
        }
        // CR 701.8a
        // CR 702.12b: a permanent with indestructible cannot be destroyed.
        Effect::Destroy { target } => {
            for object_id in referenced_objects(state, target, context)? {
                let can_be_destroyed = permanent(state, object_id).is_some()
                    && !state.has_effective_keyword(object_id, &Keyword::Indestructible);
                if can_be_destroyed {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        // CR 701.13a
        Effect::Exile { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.find_zone(object_id).is_some() {
                    state.move_object(object_id, ZoneType::Exile);
                }
            }
        }
        Effect::Bounce { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.find_zone(object_id).is_some() {
                    state.move_object(object_id, ZoneType::Hand);
                }
            }
        }
        // CR 701.26a
        Effect::Tap { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.tapped = true;
                }
            }
        }
        // CR 701.26b
        Effect::Untap { target } => {
            for object_id in referenced_objects(state, target, context)? {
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
            let count = eval_value(state, count, context)?;
            for object_id in referenced_objects(state, target, context)? {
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
            let count = eval_value(state, count, context)?;
            for object_id in referenced_objects(state, target, context)? {
                if let Some(card) = permanent_mut(state, object_id) {
                    card.remove_counters(counter, count);
                }
            }
        }
        // CR 701.6a
        Effect::Counter { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if state.stack.contains(&object_id) {
                    state.send_to_graveyard(object_id);
                }
            }
        }
        Effect::Sequence(effects) => {
            for child in effects.iter().rev() {
                work.push(child.clone());
            }
        }
        Effect::Conditional {
            condition,
            then_effect,
            else_effect,
        } => {
            if condition_holds(state, condition, &context.controller)? {
                work.push((**then_effect).clone());
            } else if let Some(child) = else_effect {
                work.push((**child).clone());
            }
        }
        Effect::Choose { count, options } => {
            start_choose(state, *count, options, context, work, completion)?;
        }
        // CR 611.2a, 613.4c: the change lasts until end of turn.
        Effect::ModifyPowerToughness {
            target,
            power,
            toughness,
        } => {
            let objects = referenced_objects(state, target, context)?;
            let modification = Modification::ModifyPT {
                power: *power,
                toughness: *toughness,
            };
            extended::add_continuous(
                state,
                context,
                objects,
                Layer::PowerToughnessC,
                modification,
                Duration::UntilEndOfTurn,
            );
        }
        Effect::Extended(effect) => extended::resolve(state, effect, context, work, completion)?,
        // ForEach has no way to name the object of each pass.
        Effect::ForEach { .. } | Effect::Custom { .. } => {
            return Err(ActionError::Unimplemented(effect.name().into()));
        }
    }
    Ok(())
}

/// CR 701.8a: the discarding player chooses the cards. A player with no
/// more cards than the count discards their hand without a choice.
fn start_discard(
    state: &mut GameState,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let count = eval_value(state, count, context)?;
    if count == 0 {
        return Ok(());
    }

    let players = referenced_players(state, player, context);
    let mut players = players.into_iter().peekable();
    while let Some(player_id) = players.next() {
        let hand: Vec<ObjectId> = state
            .player_zones
            .get(&player_id)
            .map(|zones| zones.hand.iter().copied().collect())
            .unwrap_or_default();
        if hand.is_empty() {
            continue;
        }
        if hand.len() as u32 <= count {
            for object_id in hand {
                state.move_object(object_id, ZoneType::Graveyard);
            }
            continue;
        }

        let continuation = Continuation::new(
            context.clone(),
            work.to_vec(),
            completion.clone(),
            AnswerContinuation::Continue,
        );
        state.pending_decision = Some(discard_decision(
            state,
            &player_id,
            count,
            players.collect(),
            continuation,
        ));
        return Ok(());
    }
    Ok(())
}

fn start_choose(
    state: &mut GameState,
    count: u32,
    options: &[Effect],
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    if count == 0 || options.is_empty() {
        return Ok(());
    }
    if count as usize >= options.len() {
        for option in options.iter().rev() {
            work.push(option.clone());
        }
        return Ok(());
    }

    let labels = options
        .iter()
        .map(|option| option.name().to_string())
        .collect();
    let continuation = Continuation::new(
        context.clone(),
        work.clone(),
        completion.clone(),
        AnswerContinuation::ChooseOptions {
            options: options.to_vec(),
        },
    );
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseMode {
            min: count,
            max: count,
            options: labels,
        },
        prompt: format!("Choose {count} option(s)"),
        continuation,
    });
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
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    let definition: CardDefinition = match source {
        TokenSource::Defined(token) => token.clone().into(),
        TokenSource::CopyOf(_) => return Err(ActionError::Unimplemented(TOKEN_COPY.into())),
    };

    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    enter_battlefield_resuming(state, id, resume)
}

fn eval_value(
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

fn referenced_targets(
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

fn referenced_objects(
    state: &GameState,
    spec: &TargetSpec,
    context: &ResolutionContext,
) -> Result<Vec<ObjectId>, ActionError> {
    Ok(referenced_targets(state, spec, context)?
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
