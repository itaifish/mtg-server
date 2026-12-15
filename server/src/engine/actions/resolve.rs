use rand::seq::SliceRandom;

use crate::game::ability::IMPRINT_COUNTER_PREFIX;
use crate::game::card::{CardDefinition, CardInstance, ObjectId, PlayerId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::{
    target_requirements, Effect, LookKind, LookState, PlayerSpec, SearchState, TargetSpec,
    TokenDefinition, TokenSource, Value,
};
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    AnswerContinuation, AttackTarget, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::activate::{choose_cost_object, continue_activation};
use super::choice::discard_decision;
use super::etb::{enter_battlefield_resuming, enter_battlefield_under, Entry};
use super::legality::{illegal, is_legal_target_from, OBJECT_NOT_FOUND};
use super::selector::{condition_holds_from, select};
use super::ActionError;

pub(super) mod deck;
mod extended;

const STACK_EMPTY: &str = "stack is empty";
const TOKEN_COPY: &str = "a token that is a copy";
const FIND_NOTHING: &str = "Find nothing";
const ARMY: &str = "Army";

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
            is_legal_target_from(
                state,
                &entry.controller,
                Some(entry.source_id()),
                kinds,
                target,
            )
            .then(|| target.clone())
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
                    if create_token(state, &player_id, token, context, Some(resume))?
                        == Entry::AwaitsChoice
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
        Effect::SearchLibrary {
            filter,
            destination,
            count,
            reveal,
            tapped,
            shuffle,
        } => {
            let search = SearchState {
                player: PlayerSpec::Controller,
                filter: filter.clone(),
                destination: *destination,
                remaining: *count,
                reveal: *reveal,
                tapped: *tapped,
                shuffle: *shuffle,
                found: vec![],
                may_cast_free: false,
            };
            search_step(state, search, context, work, completion)?;
        }
        Effect::SearchStep(search) => {
            search_step(state, search.clone(), context, work, completion)?;
        }
        Effect::SearchPlace { search, index } => {
            place_found(state, search, *index, context, completion)?;
        }
        Effect::Scry { count, player } => {
            start_look(state, LookKind::Scry, count, player, context)?;
        }
        Effect::Surveil { count, player } => {
            start_look(state, LookKind::Surveil, count, player, context)?;
        }
        Effect::LookStep(look) => {
            look_step(state, look.clone(), context);
        }
        Effect::FinishLook(look) => {
            finish_look(state, look, context);
        }
        Effect::SetTapped { object_id, tapped } => {
            if let Some(card) = state.objects.get_mut(object_id) {
                card.tapped = *tapped;
            }
        }
        Effect::ActivateStep(activation) => {
            continue_activation(state, activation.clone())?;
        }
        Effect::ActivateChosen {
            activation,
            object_id,
        } => {
            choose_cost_object(state, activation.clone(), *object_id)?;
        }
        Effect::CreateTokenAttacking {
            token,
            count,
            player,
        } => {
            let count = eval_value(state, count, context)?;
            if count > 0 {
                ask_attack_target(state, token, count, player, context);
            }
        }
        Effect::SetAttacking {
            token,
            remaining,
            player,
            target,
        } => {
            let owner = referenced_players(state, player, context)
                .first()
                .cloned()
                .unwrap_or_else(|| context.controller.clone());
            let id = new_token(state, &owner, token, context)?;
            let resume = Continuation::effects(
                context.clone(),
                vec![Effect::AddAttacker {
                    token: token.clone(),
                    token_id: id,
                    remaining: *remaining,
                    player: player.clone(),
                    target: target.clone(),
                }],
                completion.clone(),
            );
            if enter_battlefield_resuming(state, id, Some(resume))? == Entry::Entered {
                if let Some(card) = state.objects.get_mut(&id) {
                    card.tapped = true;
                }
                add_attacker(state, token, id, *remaining, player, target, context)?;
            }
        }
        Effect::AddAttacker {
            token,
            token_id,
            remaining,
            player,
            target,
        } => {
            if let Some(card) = state.objects.get_mut(token_id) {
                card.tapped = true;
            }
            add_attacker(state, token, *token_id, *remaining, player, target, context)?;
        }
        Effect::Amass {
            subtype,
            count,
            player,
        } => {
            let count = eval_value(state, count, context)?;
            amass(state, subtype, count, player, context, completion)?;
        }
        Effect::Imprint { filter } => {
            let source_id = context.source_id;
            let controller = context.controller.clone();
            state.pending_decision = Some(PendingDecision {
                player_id: controller,
                kind: DecisionKind::YesNo,
                prompt: "Exile a card from your hand with this land?".into(),
                continuation: Continuation::after(AnswerContinuation::YesNo {
                    yes: vec![Effect::ImprintChoose {
                        filter: filter.clone(),
                        source_id,
                    }],
                    no: vec![],
                }),
            });
        }
        Effect::ImprintChoose { filter, source_id } => {
            let player_id = context.controller.clone();
            let hand = state
                .player_zones
                .get(&player_id)
                .map(|zones| zones.hand.iter().copied().collect::<Vec<_>>())
                .unwrap_or_default();
            let legal: Vec<ObjectId> = hand
                .into_iter()
                .filter(|id| {
                    state
                        .objects
                        .get(id)
                        .is_some_and(|card| filter.matches(&card.definition))
                })
                .collect();
            if legal.is_empty() {
                return Ok(());
            }
            let options = legal
                .iter()
                .map(|id| {
                    state
                        .objects
                        .get(id)
                        .map(|card| card.definition.name.clone())
                        .unwrap_or_else(|| format!("Object {id}"))
                })
                .collect();
            let effects = legal
                .into_iter()
                .map(|card_id| Effect::ImprintChosen {
                    card_id,
                    source_id: *source_id,
                })
                .collect();
            state.pending_decision = Some(PendingDecision {
                player_id,
                kind: DecisionKind::ChooseMode {
                    min: 1,
                    max: 1,
                    options,
                },
                prompt: "Choose a card to exile with this land".into(),
                continuation: Continuation::after(AnswerContinuation::ChooseOptions {
                    options: effects,
                }),
            });
        }
        Effect::ImprintChosen { card_id, source_id } => {
            state.move_object(*card_id, ZoneType::Exile);
            if let Some(source) = state.objects.get_mut(source_id) {
                source.add_counters(
                    CounterType::Named(format!("{IMPRINT_COUNTER_PREFIX}{card_id}")),
                    1,
                );
            }
        }
        Effect::ReturnImprinted => {
            let source_id = context.source_id;
            let mut imprinted = None;
            if let Some(source) = state.objects.get_mut(&source_id) {
                let counter = source
                    .counters
                    .iter()
                    .find_map(|entry| match &entry.counter_type {
                        CounterType::Named(name) => name
                            .strip_prefix(IMPRINT_COUNTER_PREFIX)
                            .and_then(|id| id.parse::<ObjectId>().ok())
                            .map(|id| (entry.counter_type.clone(), id)),
                        _ => None,
                    });
                if let Some((counter, card_id)) = counter {
                    source.remove_counters(&counter, 1);
                    imprinted = Some(card_id);
                }
            }
            if let Some(card_id) = imprinted {
                if state.exile.contains(&card_id) {
                    state.move_object(card_id, ZoneType::Hand);
                }
            }
        }
        Effect::AmassChosen {
            army_id,
            subtype,
            count,
        } => {
            let count = eval_value(state, count, context)?;
            finish_amass(state, *army_id, subtype, count);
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
            if condition_holds_from(state, condition, &context.controller, context.source_id)? {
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
    context: &ResolutionContext,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    let id = new_token(state, owner, source, context)?;
    enter_battlefield_resuming(state, id, resume)
}

/// Creates a token object in no zone and returns its id.
fn new_token(
    state: &mut GameState,
    owner: &str,
    source: &TokenSource,
    context: &ResolutionContext,
) -> Result<ObjectId, ActionError> {
    let definition = token_definition(state, source, context)?;
    let id = state.new_object_id();
    state
        .objects
        .insert(id, CardInstance::new(id, owner, definition));
    Ok(id)
}

/// CR 707.2: a token that is a copy takes the copiable values of the
/// object it copies. Continuous effects on that object are not copied.
fn token_definition(
    state: &GameState,
    source: &TokenSource,
    context: &ResolutionContext,
) -> Result<CardDefinition, ActionError> {
    match source {
        TokenSource::Defined(token) => Ok(token.clone().into()),
        TokenSource::Named(name) => crate::cards::tokens::by_name(name)
            .map(Into::into)
            .ok_or_else(|| illegal(TOKEN_COPY)),
        TokenSource::CopyOf(target) => {
            let object_id = referenced_targets(state, target, context)?
                .into_iter()
                .find_map(|target| match target {
                    SpellTarget::Object(object_id) => Some(object_id),
                    SpellTarget::Player(_) => None,
                })
                .ok_or_else(|| illegal(TOKEN_COPY))?;
            token_definition_of_object(state, object_id)
        }
    }
}

/// CR 707.2: the copiable values of the object `object_id`.
pub(super) fn token_definition_of_object(
    state: &GameState,
    object_id: ObjectId,
) -> Result<CardDefinition, ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(TOKEN_COPY))?;
    let mut definition = card.definition.clone();
    // CR 707.2, 712.8e: a copy takes only the face that is up, so it is
    // not a double-faced card and cannot transform.
    definition.back_face = None;
    definition.token_source = Some(TokenDefinition {
        name: definition.name.clone(),
        card_types: definition.card_types.clone(),
        subtypes: definition.subtypes.clone(),
        colors: definition.colors.clone(),
        power: definition.power,
        toughness: definition.toughness,
        keywords: definition.keywords.clone(),
        abilities: definition.abilities.clone(),
    });
    Ok(definition)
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

fn search_player(state: &GameState, player: &PlayerSpec, context: &ResolutionContext) -> PlayerId {
    referenced_players(state, player, context)
        .into_iter()
        .next()
        .unwrap_or_else(|| context.controller.clone())
}

/// CR 701.23: the searching player looks at their library and may find a
/// card. The engine asks for one card at a time so the answer travels with
/// the effect that resumes the search.
fn search_step(
    state: &mut GameState,
    search: SearchState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, &search.player, context);
    if search.remaining == 0 {
        return place_found(state, &search, 0, context, completion);
    }

    let library = state
        .player_zones
        .get(&player_id)
        .map(|zones| zones.library.clone())
        .unwrap_or_default();
    let mut options = vec![];
    let mut effects = vec![];
    for object_id in library.into_iter().rev() {
        if search.found.contains(&object_id) {
            continue;
        }
        let Some(card) = state.objects.get(&object_id) else {
            continue;
        };
        if !search.filter.matches(&card.definition) {
            continue;
        }
        let mut next = search.clone();
        next.found.push(object_id);
        next.remaining -= 1;
        options.push(card.definition.name.clone());
        effects.push(Effect::SearchStep(next));
    }

    if options.is_empty() {
        return place_found(state, &search, 0, context, completion);
    }

    // CR 701.23b: a player may fail to find a card with the stated quality.
    options.push(FIND_NOTHING.into());
    effects.push(Effect::SearchPlace {
        search: search.clone(),
        index: 0,
    });

    let continuation = Continuation::new(
        context.clone(),
        work.to_vec(),
        completion.clone(),
        AnswerContinuation::ChooseOptions { options: effects },
    );
    state.pending_decision = Some(PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: format!(
            "Search your library ({} card(s) left to find)",
            search.remaining
        ),
        continuation,
    });
    Ok(())
}

/// CR 701.24b: the cards found by the search are not shuffled into the
/// library. They are put in their destination afterwards.
fn place_found(
    state: &mut GameState,
    search: &SearchState,
    index: usize,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, &search.player, context);
    if search.shuffle {
        if let Some(zones) = state.player_zones.get_mut(&player_id) {
            zones.library.retain(|id| !search.found.contains(id));
            zones.library.shuffle(&mut state.rng);
        }
    }

    let Some(object_id) = search.found.get(index).copied() else {
        return Ok(());
    };
    let next = index + 1;
    let mut next_search = search.clone();
    next_search.shuffle = false;

    match search.destination {
        ZoneType::Library => {
            // CR 701.23: putting the found cards on top does not change
            // their zone.
            if let Some(zones) = state.player_zones.get_mut(&player_id) {
                zones.library.retain(|id| *id != object_id);
                zones.library.push(object_id);
            }
        }
        ZoneType::Battlefield => {
            let mut resume_effects = vec![];
            if search.tapped {
                resume_effects.push(Effect::SetTapped {
                    object_id,
                    tapped: true,
                });
            }
            resume_effects.push(Effect::SearchPlace {
                search: next_search.clone(),
                index: next,
            });
            let resume = Continuation::effects(context.clone(), resume_effects, completion.clone());
            if enter_battlefield_under(state, object_id, &player_id, Some(resume))?
                == Entry::Entered
            {
                if search.tapped {
                    if let Some(card) = state.objects.get_mut(&object_id) {
                        card.tapped = true;
                    }
                }
            } else {
                return Ok(());
            }
        }
        ZoneType::Hand | ZoneType::Graveyard | ZoneType::Exile => {
            state.move_object(object_id, search.destination);
            if search.destination == ZoneType::Exile && search.may_cast_free {
                state.add_rule_effect(
                    crate::game::continuous::RuleEffectKind::MayCastFree {
                        object_id,
                        player: player_id.clone(),
                    },
                    crate::game::continuous::Duration::UntilEndOfTurn,
                );
            }
        }
        ZoneType::Stack | ZoneType::Command | ZoneType::None => {
            return Err(illegal("a search cannot put a card there"));
        }
    }

    if next < search.found.len() {
        return place_found(state, &next_search, next, context, completion);
    }
    Ok(())
}

/// CR 701.22a, 701.25a: look at the top cards, then order them. Scry puts
/// some on the bottom, surveil puts some in the graveyard.
fn start_look(
    state: &mut GameState,
    kind: LookKind,
    count: &Value,
    player: &PlayerSpec,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    let count = eval_value(state, count, context)?;
    let player_id = search_player(state, player, context);
    let library = state
        .player_zones
        .get(&player_id)
        .map(|zones| zones.library.clone())
        .unwrap_or_default();
    let count = (count as usize).min(library.len());
    if count == 0 {
        return Ok(());
    }
    let looked_at = library[library.len() - count..]
        .iter()
        .rev()
        .copied()
        .collect();
    let look = LookState {
        kind,
        player: player.clone(),
        looked_at,
        index: 0,
        bottom: vec![],
        top: vec![],
        ordered_top: vec![],
        ordered_bottom: vec![],
        bottom_ordered: false,
        top_ordered: false,
    };
    look_step(state, look, context);
    Ok(())
}

fn look_step(state: &mut GameState, mut look: LookState, context: &ResolutionContext) {
    let player_id = search_player(state, &look.player, context);
    if look.index < look.looked_at.len() {
        let object_id = look.looked_at[look.index];
        let name = state
            .objects
            .get(&object_id)
            .map(|card| card.definition.name.clone())
            .unwrap_or_else(|| format!("Object {object_id}"));
        let mut yes_state = look.clone();
        yes_state.index += 1;
        yes_state.bottom.push(object_id);
        let mut no_state = look.clone();
        no_state.index += 1;
        no_state.top.push(object_id);
        let question = match look.kind {
            LookKind::Scry => format!("Put {name} on the bottom of your library?"),
            LookKind::Surveil => format!("Put {name} into your graveyard?"),
        };
        state.pending_decision = Some(PendingDecision {
            player_id,
            kind: DecisionKind::YesNo,
            prompt: question,
            continuation: Continuation::after(AnswerContinuation::YesNo {
                yes: vec![Effect::LookStep(yes_state)],
                no: vec![Effect::LookStep(no_state)],
            }),
        });
        return;
    }

    if !look.top_ordered {
        if look.top.len() <= 1 {
            look.ordered_top.append(&mut look.top);
            look.top_ordered = true;
            look_step(state, look, context);
            return;
        }
        let options: Vec<String> = look
            .top
            .iter()
            .map(|id| {
                state
                    .objects
                    .get(id)
                    .map(|card| card.definition.name.clone())
                    .unwrap_or_else(|| format!("Object {id}"))
            })
            .collect();
        let effects = look
            .top
            .iter()
            .map(|id| {
                let mut next = look.clone();
                next.top.retain(|other| other != id);
                next.ordered_top.push(*id);
                Effect::LookStep(next)
            })
            .collect();
        state.pending_decision = Some(order_decision(
            player_id,
            "Choose the next card for the top of your library",
            options,
            effects,
        ));
        return;
    }

    if !look.bottom_ordered {
        if look.bottom.len() <= 1 {
            look.ordered_bottom.append(&mut look.bottom);
            look.bottom_ordered = true;
            look_step(state, look, context);
            return;
        }
        let options: Vec<String> = look
            .bottom
            .iter()
            .map(|id| {
                state
                    .objects
                    .get(id)
                    .map(|card| card.definition.name.clone())
                    .unwrap_or_else(|| format!("Object {id}"))
            })
            .collect();
        let effects = look
            .bottom
            .iter()
            .map(|id| {
                let mut next = look.clone();
                next.bottom.retain(|other| other != id);
                next.ordered_bottom.push(*id);
                Effect::LookStep(next)
            })
            .collect();
        let prompt = match look.kind {
            LookKind::Scry => "Choose the next card for the bottom of your library",
            LookKind::Surveil => "Choose the next card for your graveyard",
        };
        state.pending_decision = Some(order_decision(player_id, prompt, options, effects));
        return;
    }

    finish_look(state, &look, context);
}

fn order_decision(
    player_id: PlayerId,
    prompt: &str,
    options: Vec<String>,
    effects: Vec<Effect>,
) -> PendingDecision {
    PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: prompt.to_string(),
        continuation: Continuation::after(AnswerContinuation::ChooseOptions { options: effects }),
    }
}

fn finish_look(state: &mut GameState, look: &LookState, context: &ResolutionContext) {
    let player_id = search_player(state, &look.player, context);
    if look.kind == LookKind::Surveil {
        for object_id in &look.ordered_bottom {
            if state.find_zone(*object_id).is_some() {
                state.move_object(*object_id, ZoneType::Graveyard);
            }
        }
    } else {
        put_on_bottom(state, &player_id, &look.ordered_bottom);
    }
    put_on_top(state, &player_id, &look.ordered_top);
}

/// Puts cards on top of the library in the given top-to-bottom order.
fn put_on_top(state: &mut GameState, player_id: &str, order: &[ObjectId]) {
    let Some(zones) = state.player_zones.get_mut(player_id) else {
        return;
    };
    for object_id in order.iter().rev() {
        zones.library.retain(|id| id != object_id);
        zones.library.push(*object_id);
    }
}

/// Puts cards on the bottom of the library in the given top-to-bottom order.
fn put_on_bottom(state: &mut GameState, player_id: &str, order: &[ObjectId]) {
    let Some(zones) = state.player_zones.get_mut(player_id) else {
        return;
    };
    for object_id in order {
        zones.library.retain(|id| id != object_id);
        zones.library.insert(0, *object_id);
    }
}

/// CR 508.4: the controller chooses which defending player or planeswalker
/// each token attacks as it enters.
fn ask_attack_target(
    state: &mut GameState,
    token: &TokenSource,
    remaining: u32,
    player: &PlayerSpec,
    context: &ResolutionContext,
) {
    let player_id = search_player(state, player, context);
    let targets = crate::engine::legal_actions::attack_targets(state, &player_id);
    if targets.is_empty() {
        if let Ok(id) = new_token(state, &player_id, token, context) {
            let resume = Continuation::effects(
                context.clone(),
                vec![Effect::SetTapped {
                    object_id: id,
                    tapped: true,
                }],
                ResolutionCompletion::Nothing,
            );
            if enter_battlefield_resuming(state, id, Some(resume)).is_ok() {
                if let Some(card) = state.objects.get_mut(&id) {
                    card.tapped = true;
                }
            }
        }
        return;
    }
    let options: Vec<String> = targets
        .iter()
        .map(|target| match target {
            AttackTarget::Player(id) => format!("Attack {id}"),
            AttackTarget::Planeswalker(id) => format!("Attack planeswalker {id}"),
            AttackTarget::Battle(id) => format!("Attack battle {id}"),
        })
        .collect();
    let effects = targets
        .into_iter()
        .map(|target| Effect::SetAttacking {
            token: token.clone(),
            remaining,
            player: player.clone(),
            target,
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: "Choose what the token attacks".into(),
        continuation: Continuation::after(AnswerContinuation::ChooseOptions { options: effects }),
    });
}

fn add_attacker(
    state: &mut GameState,
    token: &TokenSource,
    token_id: ObjectId,
    remaining: u32,
    player: &PlayerSpec,
    target: &AttackTarget,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    let Some(mut combat) = state.combat.clone() else {
        return Ok(());
    };
    let controller = state
        .objects
        .get(&token_id)
        .map(|card| card.controller().clone())
        .unwrap_or_else(|| context.controller.clone());
    let target_is_legal = match target {
        AttackTarget::Player(player_id) => {
            player_id != &controller && state.living_turn_order.contains(player_id)
        }
        AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => {
            state.battlefield.contains(object_id)
                && state.objects.get(object_id).is_some_and(|card| {
                    card.controller() != &controller
                        && match target {
                            AttackTarget::Planeswalker(_) => {
                                state.effective_card(*object_id).is_some_and(|effective| {
                                    effective
                                        .card_types
                                        .contains(&crate::game::card::CardType::Planeswalker)
                                })
                            }
                            AttackTarget::Battle(_) => {
                                state.effective_card(*object_id).is_some_and(|effective| {
                                    effective
                                        .card_types
                                        .contains(&crate::game::card::CardType::Battle)
                                })
                            }
                            AttackTarget::Player(_) => false,
                        }
                })
        }
    };
    if target_is_legal {
        combat.attackers.push(crate::game::state::AttackerInfo {
            object_id: token_id,
            target: target.clone(),
        });
        state.combat = Some(combat);
    }
    if remaining > 1 {
        ask_attack_target(state, token, remaining - 1, player, context);
    }
    Ok(())
}

fn amass(
    state: &mut GameState,
    subtype: &str,
    count: u32,
    player: &PlayerSpec,
    context: &ResolutionContext,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let player_id = search_player(state, player, context);
    let armies: Vec<ObjectId> = state
        .battlefield
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() == &player_id)
                && state.effective_card(**object_id).is_some_and(|card| {
                    card.is_creature() && card.subtypes.iter().any(|candidate| candidate == ARMY)
                })
        })
        .copied()
        .collect();

    if armies.is_empty() {
        let token = TokenSource::Defined(crate::cards::tokens::army(subtype));
        let id = new_token(state, &player_id, &token, context)?;
        let resume = Continuation::effects(
            context.clone(),
            vec![Effect::AmassChosen {
                army_id: id,
                subtype: subtype.to_string(),
                count: Value::Constant(count),
            }],
            completion.clone(),
        );
        if enter_battlefield_resuming(state, id, Some(resume))? == Entry::Entered {
            finish_amass(state, id, subtype, count);
        }
        return Ok(());
    }

    if armies.len() == 1 {
        finish_amass(state, armies[0], subtype, count);
        return Ok(());
    }

    let options = armies
        .iter()
        .map(|id| {
            state
                .objects
                .get(id)
                .map(|card| card.definition.name.clone())
                .unwrap_or_else(|| format!("Object {id}"))
        })
        .collect();
    let effects = armies
        .into_iter()
        .map(|army_id| Effect::AmassChosen {
            army_id,
            subtype: subtype.to_string(),
            count: Value::Constant(count),
        })
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id,
        kind: DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options,
        },
        prompt: "Choose an Army to amass".into(),
        continuation: Continuation::after(AnswerContinuation::ChooseOptions { options: effects }),
    });
    Ok(())
}

/// CR 701.47a: put N +1/+1 counters on the Army and make it the subtype in
/// addition to its other types.
fn finish_amass(state: &mut GameState, army_id: ObjectId, subtype: &str, count: u32) {
    if let Some(card) = state.objects.get_mut(&army_id) {
        card.add_counters(CounterType::plus_one_plus_one(), count);
    }
    let already_has_subtype = state
        .effective_card(army_id)
        .is_some_and(|card| card.subtypes.iter().any(|existing| existing == subtype));
    if !already_has_subtype {
        state.continuous_effects.add(ContinuousEffect::new(
            army_id,
            Layer::Type,
            Duration::WhileSourceOnBattlefield,
            AffectedSelector::Object(army_id),
            Modification::AddTypes {
                card_types: vec![],
                subtypes: vec![subtype.to_string()],
                supertypes: vec![],
            },
        ));
    }
}
