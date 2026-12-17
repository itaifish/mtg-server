use rand::seq::SliceRandom;

use crate::engine::actions::cast::{advance_cast, CastProgress};
use crate::engine::actions::etb::enter_battlefield_under;
use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::ActionError;
use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{
    bind_x, ExtendedAnswer, ExtendedEffect, ObjectEpoch, ObjectRef,
};
use crate::game::effect::ponza::{
    copy_from_exile_ability, is_copy_from_exile_ability, PonzaEffect,
};
use crate::game::effect::{target_requirements, Effect, PlayerSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::object_name;
use super::super::refs::referenced_objects;
use super::continuation;

const COPY_TARGET_PROMPT: &str = "Choose a target for the copy";
const ONE_TARGET: u32 = 1;
/// The X that the targets of the copy are read with before X is announced.
const UNANNOUNCED_X: u32 = 0;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &PonzaEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        PonzaEffect::RevealUntilArtifact => {
            reveal_until_artifact(state, context, work, completion)?;
        }
        PonzaEffect::ShuffleThenExileUntilNonland => {
            shuffle_then_exile_until_nonland(state, &context.controller);
        }
        PonzaEffect::CopySourceMayCast => offer_copy(state, context, work, completion),
        PonzaEffect::CastCopyOf { card, targets } => {
            cast_copy(state, card, targets, context, work, completion)?;
        }
        PonzaEffect::DestroyWithoutRegeneration { target } => {
            for object_id in referenced_objects(state, target, context)? {
                state.destroy_without_regeneration(object_id);
            }
        }
        PonzaEffect::CounterUnlessPaysLife { entry, life } => {
            let entries = match entry {
                ObjectRef::Spec(spec) => referenced_objects(state, spec, context)?,
                ObjectRef::Bound(entry_id) => vec![*entry_id],
                ObjectRef::EventObject => vec![],
            };
            for entry_id in entries {
                counter_unless_life_paid(state, entry_id, *life, context, work, completion);
                if state.pending_decision.is_some() {
                    break;
                }
            }
        }
        PonzaEffect::PayLifeOrCounter {
            player,
            life,
            entry,
        } => {
            if !state.pay_life(player, *life) {
                state.counter_stack_entry(*entry);
            }
        }
    }
    Ok(())
}

fn has_card_type(state: &GameState, object_id: ObjectId, card_type: CardType) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.card_types.contains(&card_type))
}

fn library_from_top(state: &GameState, player_id: &str) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| zones.library.iter().rev().copied().collect())
        .unwrap_or_default()
}

/// CR 701.20b: the revealed cards stay in the library until the artifact
/// card is found. A library with no artifact card is revealed in full.
fn reveal_until_artifact(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let controller = context.controller.clone();
    let mut revealed = vec![];
    let mut artifact = None;
    for card in library_from_top(state, &controller) {
        revealed.push(card);
        if has_card_type(state, card, CardType::Artifact) {
            artifact = Some(card);
            break;
        }
    }
    let revealed_count = u32::try_from(revealed.len()).unwrap_or(u32::MAX);
    let rest: Vec<ObjectId> = revealed
        .into_iter()
        .filter(|card| Some(*card) != artifact)
        .collect();
    work.push(
        ExtendedEffect::DamagePlayers {
            amount: Value::Constant(revealed_count),
            player: PlayerSpec::Controller,
        }
        .into(),
    );
    work.push(ControlEffect::BottomInRandomOrder { cards: rest }.into());
    let Some(artifact) = artifact else {
        return Ok(());
    };
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    enter_battlefield_under(state, artifact, &controller, Some(resume)).map(|_| ())
}

/// CR 400.7: the nonland card gets the ability as the object it is in
/// exile now.
fn shuffle_then_exile_until_nonland(state: &mut GameState, player_id: &str) {
    if let Some(zones) = state.player_zones.get_mut(player_id) {
        zones.library.shuffle(&mut state.rng);
    }
    for card in library_from_top(state, player_id) {
        state.move_object(card, ZoneType::Exile);
        if !state.exile.contains(&card) {
            return;
        }
        if has_card_type(state, card, CardType::Land) {
            continue;
        }
        if let Some(exiled) = state.objects.get_mut(&card) {
            let ability = copy_from_exile_ability(exiled.zone_timestamp);
            exiled
                .definition
                .abilities
                .activated
                .entry(ZoneType::Exile)
                .or_default()
                .push(ability);
        }
        return;
    }
}

/// CR 707.12: the copy is cast while the ability resolves, so the player
/// is asked only when they can cast a spell then.
fn offer_copy(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let card_id = context.source_id;
    if !state.exile.contains(&card_id) {
        return;
    }
    // CR 307.5: a player who can cast spells only when they could cast a
    // sorcery can't cast one while an ability resolves.
    if state.casts_only_as_sorcery(&context.controller) {
        return;
    }
    let Some(card) = state.object_epoch(card_id) else {
        return;
    };
    let name = object_name(state, card_id);
    let cast = PonzaEffect::CastCopyOf {
        card,
        targets: vec![],
    };
    let answer = AnswerContinuation::YesNo {
        yes: vec![cast.into()],
        no: vec![],
    };
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: format!("Cast a copy of {name}?"),
        continuation: continuation(context, work, completion, answer),
    });
}

/// CR 707.2: the copy has the card's values without the ability that an
/// effect gave the card.
fn copied_definition(state: &GameState, card: &ObjectEpoch) -> Option<CardDefinition> {
    if !state.is_exiled_at_epoch(card) {
        return None;
    }
    let mut definition = state.objects.get(&card.object_id)?.definition.clone();
    let activated = &mut definition.abilities.activated;
    if let Some(abilities) = activated.get_mut(&ZoneType::Exile) {
        abilities.retain(|ability| !is_copy_from_exile_ability(ability));
        if abilities.is_empty() {
            activated.remove(&ZoneType::Exile);
        }
    }
    Some(definition)
}

/// CR 707.12: the copy is made in exile and cast from there for its costs
/// while the ability resolves. CR 601.2c: a spell with no modes gets its
/// targets here, one decision for each.
fn cast_copy(
    state: &mut GameState,
    card: &ObjectEpoch,
    targets: &[SpellTarget],
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(definition) = copied_definition(state, card) else {
        return Ok(());
    };
    let controller = context.controller.clone();
    let is_modal = definition.casting.modes.is_some();
    let requirements = match (&definition.spell_effect, is_modal) {
        (Some(effect), false) => {
            let mut effect = effect.clone();
            bind_x(&mut effect, UNANNOUNCED_X);
            target_requirements(&effect)
        }
        _ => vec![],
    };
    if let Some(kinds) = requirements.get(targets.len()) {
        let legal: Vec<SpellTarget> =
            legal_targets_from(state, &controller, Some(card.object_id), kinds)
                .into_iter()
                .filter(|target| !targets.contains(target))
                .collect();
        if legal.is_empty() {
            return Ok(());
        }
        let answer = AnswerContinuation::Extended(ExtendedAnswer::PaidCopyCastTarget {
            card: *card,
            targets: targets.to_vec(),
        });
        state.pending_decision = Some(PendingDecision {
            player_id: controller,
            kind: DecisionKind::ChooseObjects {
                min: ONE_TARGET,
                max: ONE_TARGET,
                legal,
                reveal_hidden: false,
                allow_repeats: false,
            },
            prompt: COPY_TARGET_PROMPT.into(),
            continuation: continuation(context, work, completion, answer),
        });
        return Ok(());
    }

    let copy_id = state.new_object_id();
    let mut copy = CardInstance::new(copy_id, controller.clone(), definition);
    copy.is_copy = true;
    state.objects.insert(copy_id, copy);
    state.exile.insert(copy_id);
    if let Some(object) = state.object_epoch(copy_id) {
        state.add_rule_effect(
            RuleEffectKind::MayCast {
                object,
                player: controller.clone(),
            },
            Duration::UntilEndOfTurn,
        );
    }
    let request = CastRequest {
        object_id: copy_id,
        targets: (!is_modal).then(|| targets.to_vec()),
        asked: true,
        in_resolution: true,
        ..Default::default()
    };
    match advance_cast(state, &controller, request) {
        Ok(CastProgress::Cast) => Ok(()),
        // CR 608.2g: the rest of the resolution waits for the choices of
        // the cast.
        Ok(CastProgress::AwaitsChoice) => {
            let resolution =
                Continuation::effects(context.clone(), work.to_vec(), completion.clone());
            if let Some(decision) = state.pending_decision.as_mut() {
                decision.continuation.carry(resolution);
            }
            Ok(())
        }
        // CR 707.12, 704.5e: a copy that can't be cast ceases to exist.
        Err(ActionError::Illegal(reason)) => {
            tracing::info!(player_id = controller, reason, "the copy was not cast");
            state.remove_token(copy_id);
            Ok(())
        }
        Err(error) => {
            state.remove_token(copy_id);
            Err(error)
        }
    }
}

/// CR 118.12a: the controller of the spell or ability chooses whether to
/// pay. CR 119.4, 119.8: a player who can't pay the life isn't asked.
fn counter_unless_life_paid(
    state: &mut GameState,
    entry_id: ObjectId,
    life: u32,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let Some(payer) = state
        .stack
        .entry(entry_id)
        .map(|entry| entry.controller.clone())
    else {
        return;
    };
    if !state.can_pay_life(&payer, life) {
        state.counter_stack_entry(entry_id);
        return;
    }
    let pay = PonzaEffect::PayLifeOrCounter {
        player: payer.clone(),
        life,
        entry: entry_id,
    };
    let counter = ExtendedEffect::CounterSpell {
        spell: ObjectRef::Bound(entry_id),
    };
    let answer = AnswerContinuation::YesNo {
        yes: vec![pay.into()],
        no: vec![counter.into()],
    };
    let name = state.stack_entry_name(entry_id);
    state.pending_decision = Some(PendingDecision {
        player_id: payer,
        kind: DecisionKind::YesNo,
        prompt: format!("Pay {life} life, or {name} is countered?"),
        continuation: continuation(context, work, completion, answer),
    });
}
