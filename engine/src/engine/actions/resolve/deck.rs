use crate::game::card::{CardDefinition, CardInstance, CardType, ObjectId, PlayerId};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect};
use crate::game::effect::{
    target_requirements, Condition, Effect, Selector, TargetSpec, TokenDefinition, Value,
};
use crate::game::event::PendingTrigger;
use crate::game::mana::Color;
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::text::capitalized;
use crate::game::zone::ZoneType;

use super::super::etb::put_on_battlefield;
use super::super::selector::{condition_holds_from, select};
use super::super::ActionError;
use super::refs::{eval_value, referenced_objects};
use super::tokens::token_definition_of_object;

#[cfg(test)]
mod tests_may_prompt;
#[cfg(test)]
mod tests_may_trigger_question;
#[cfg(test)]
mod tests_token_entry;

const QUESTION_MARK: char = '?';
const FULL_STOP: char = '.';
const YOU_MAY: &str = "you may ";
const SENTENCE_BREAK: &str = ". ";

const CULL_TYPES: [CardType; 4] = [
    CardType::Artifact,
    CardType::Creature,
    CardType::Enchantment,
    CardType::Planeswalker,
];

pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::May {
            effect,
            description,
        } => may(state, context, effect, description, work, completion),
        ExtendedEffect::CreateTokenCopies { selector } => {
            create_token_copies(state, context, selector)?;
        }
        ExtendedEffect::ExileAndReturnTransformed { target } => {
            exile_and_return_transformed(state, context, target, work)?;
        }
        ExtendedEffect::Reflexive {
            effect,
            condition,
            description,
        } => reflexive(state, context, effect, condition.as_ref(), description)?,
        ExtendedEffect::ExileCardsFromGraveyards { colors } => {
            exile_cards_from_graveyards(state, colors);
        }
        ExtendedEffect::DestroyEach {
            card_types,
            max_mana_value,
        } => destroy_each(state, context, card_types, max_mana_value)?,
        ExtendedEffect::EachOpponentChoosesAndSacrificesRest => {
            let opponents: Vec<PlayerId> = state
                .living_turn_order
                .iter()
                .filter(|player| **player != context.controller)
                .cloned()
                .collect();
            if let Some((first, rest)) = opponents.split_first() {
                let cull = TypeCull::for_opponent(first, rest);
                start_type_cull(state, context, cull, work, completion)?;
            }
        }
        ExtendedEffect::DiscardThenDraw {
            discard,
            draw,
            token,
        } => discard_then_draw(
            state,
            context,
            *discard,
            *draw,
            token.clone(),
            work,
            completion,
        )?,
        _ => unreachable!("deck resolver received an effect it does not handle"),
    }
    Ok(())
}

fn may(
    state: &mut GameState,
    context: &ResolutionContext,
    effect: &Effect,
    description: &str,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let continuation = Continuation::new(
        context.clone(),
        work.to_vec(),
        completion.clone(),
        AnswerContinuation::YesNo {
            yes: vec![effect.clone()],
            no: vec![],
        },
    );
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::YesNo,
        prompt: may_prompt(description),
        continuation,
    });
}

/// The question for a "may" effect. A description that is already a
/// question keeps one question mark. A description that is the whole
/// text of a trigger asks what follows "you may": "Whenever you cast a
/// noncreature spell, you may discard a card. If you do, draw a card."
/// asks "Discard a card? If you do, draw a card."
fn may_prompt(description: &str) -> String {
    let Some((_, choice)) = description.split_once(YOU_MAY) else {
        return question(description);
    };
    match choice.split_once(SENTENCE_BREAK) {
        Some((first, rest)) => format!("{} {rest}", question(&capitalized(first))),
        None => question(&capitalized(choice)),
    }
}

fn question(statement: &str) -> String {
    format!(
        "{}{QUESTION_MARK}",
        statement.trim_end_matches([QUESTION_MARK, FULL_STOP])
    )
}

fn create_token_copies(
    state: &mut GameState,
    context: &ResolutionContext,
    selector: &Selector,
) -> Result<(), ActionError> {
    let sources: Vec<ObjectId> = select(state, selector, &context.controller)?
        .into_iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(object_id),
            SpellTarget::Player(_) => None,
        })
        .collect();
    let definitions = sources
        .into_iter()
        .map(|source_id| token_definition_of_object(state, source_id))
        .collect::<Result<Vec<_>, _>>()?;
    state.enter_together(|state| {
        for definition in definitions {
            create_token(state, &context.controller, definition);
        }
    });
    Ok(())
}

fn exile_and_return_transformed(
    state: &mut GameState,
    context: &ResolutionContext,
    target: &TargetSpec,
    work: &mut Vec<Effect>,
) -> Result<(), ActionError> {
    let mut returns = vec![];
    for object_id in referenced_objects(state, target, context)? {
        if !state.battlefield.contains(&object_id) {
            continue;
        }
        state.move_object(object_id, ZoneType::Exile);
        if !state.exile.contains(&object_id) {
            continue;
        }
        let Some(card) = state.objects.get_mut(&object_id) else {
            continue;
        };
        // CR 712.14a: a card that isn't double-faced stays in exile.
        if card.definition.back_face.is_none() {
            continue;
        }
        card.transform();
        let returned = state
            .object_epoch(object_id)
            .map(|card| BlinkEffect::ReturnExiled { card, reward: None }.into());
        returns.extend(returned);
    }
    // CR 603.6a: the cards return to the battlefield at the same time.
    work.push(EntryEffect::Together { effects: returns }.into());
    Ok(())
}

fn reflexive(
    state: &mut GameState,
    context: &ResolutionContext,
    effect: &Effect,
    condition: Option<&Condition>,
    description: &str,
) -> Result<(), ActionError> {
    let Some(condition) = condition else {
        push_reflexive(state, context, effect.clone(), description);
        return Ok(());
    };
    if !condition_holds_from(state, condition, &context.controller, context.source_id)? {
        return Ok(());
    }
    let conditional = Effect::Conditional {
        condition: condition.clone(),
        then_effect: Box::new(effect.clone()),
        else_effect: None,
    };
    push_reflexive(state, context, conditional, description);
    Ok(())
}

fn push_reflexive(
    state: &mut GameState,
    context: &ResolutionContext,
    effect: Effect,
    description: &str,
) {
    let needs_targets = !target_requirements(&effect).is_empty();
    state.pending_triggers.push(PendingTrigger {
        source_id: context.source_id,
        controller: context.controller.clone(),
        effect,
        needs_targets,
        target_optional: false,
        description: description.into(),
    });
}

fn exile_cards_from_graveyards(state: &mut GameState, colors: &[Color]) {
    let cards: Vec<ObjectId> = state
        .player_zones
        .values()
        .flat_map(|zones| zones.graveyard.iter().copied())
        .filter(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                card.definition
                    .colors
                    .iter()
                    .any(|color| colors.contains(color))
            })
        })
        .collect();
    for object_id in cards {
        state.move_object(object_id, ZoneType::Exile);
    }
}

fn destroy_each(
    state: &mut GameState,
    context: &ResolutionContext,
    card_types: &[CardType],
    max_mana_value: &Value,
) -> Result<(), ActionError> {
    let limit = eval_value(state, max_mana_value, context)?;
    let doomed: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.effective_card(*object_id).is_some_and(|card| {
                card.card_types
                    .iter()
                    .any(|card_type| card_types.contains(card_type))
            }) && state.mana_value(*object_id) <= limit
        })
        .collect();
    for object_id in doomed {
        state.destroy(object_id);
    }
    Ok(())
}

/// One opponent's progress through the choices of one permanent of each
/// type to keep.
pub(crate) struct TypeCull {
    pub(crate) opponent: PlayerId,
    pub(crate) remaining_opponents: Vec<PlayerId>,
    pub(crate) kept: Vec<ObjectId>,
    pub(crate) stage: usize,
}

impl TypeCull {
    fn for_opponent(opponent: &PlayerId, remaining_opponents: &[PlayerId]) -> Self {
        Self {
            opponent: opponent.clone(),
            remaining_opponents: remaining_opponents.to_vec(),
            kept: vec![],
            stage: 0,
        }
    }
}

fn start_type_cull(
    state: &mut GameState,
    context: &ResolutionContext,
    mut cull: TypeCull,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(card_type) = CULL_TYPES.get(cull.stage).copied() else {
        finish_type_cull(state, context, cull, work, completion)?;
        return Ok(());
    };
    let legal: Vec<SpellTarget> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                card.controller() == &cull.opponent
                    && state.effective_card(*object_id).is_some_and(|effective| {
                        !effective.card_types.contains(&CardType::Land)
                            && effective.card_types.contains(&card_type)
                    })
            })
        })
        .map(SpellTarget::Object)
        .collect();
    if legal.is_empty() {
        cull.stage += 1;
        return start_type_cull(state, context, cull, work, completion);
    }
    let TypeCull {
        opponent,
        remaining_opponents,
        kept,
        stage,
    } = cull;
    state.pending_decision = Some(PendingDecision {
        player_id: opponent.clone(),
        kind: DecisionKind::ChooseObjects {
            min: 1,
            max: 1,
            legal,
            reveal_hidden: false,
            allow_repeats: false,
        },
        prompt: format!("Choose a {card_type:?} to keep"),
        continuation: Continuation::new(
            context.clone(),
            work.to_vec(),
            completion.clone(),
            AnswerContinuation::Extended(ExtendedAnswer::TypeCull {
                opponent,
                remaining_opponents,
                kept,
                stage,
            }),
        ),
    });
    Ok(())
}

fn finish_type_cull(
    state: &mut GameState,
    context: &ResolutionContext,
    cull: TypeCull,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let sacrificed: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            !cull.kept.contains(object_id)
                && state.objects.get(object_id).is_some_and(|card| {
                    card.controller() == &cull.opponent
                        && state.effective_card(*object_id).is_some_and(|effective| {
                            !effective.card_types.contains(&CardType::Land)
                        })
                })
        })
        .collect();
    for object_id in sacrificed {
        state.sacrifice_by_controller(object_id);
    }
    if let Some((next, rest)) = cull.remaining_opponents.split_first() {
        let cull = TypeCull::for_opponent(next, rest);
        start_type_cull(state, context, cull, work, completion)?;
    }
    Ok(())
}

/// Resumes one opponent's type choices after they choose `chosen`.
pub(crate) fn continue_type_cull(
    state: &mut GameState,
    context: &ResolutionContext,
    mut cull: TypeCull,
    chosen: ObjectId,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    cull.kept.push(chosen);
    cull.stage += 1;
    start_type_cull(state, context, cull, work, completion)
}

fn discard_then_draw(
    state: &mut GameState,
    context: &ResolutionContext,
    discard: u32,
    draw: u32,
    token: Option<TokenDefinition>,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let hand: Vec<ObjectId> = state
        .player_zones
        .get(&context.controller)
        .map(|zones| zones.hand.iter().copied().collect())
        .unwrap_or_default();
    if hand.len() as u32 <= discard {
        let discarded = hand;
        finish_discard_then_draw(state, context, &discarded, draw, token);
        return Ok(());
    }
    let legal = hand.into_iter().map(SpellTarget::Object).collect();
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min: discard,
            max: discard,
            legal,
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt: format!("Choose {discard} card(s) to discard"),
        continuation: Continuation::new(
            context.clone(),
            work.to_vec(),
            completion.clone(),
            AnswerContinuation::Extended(ExtendedAnswer::DiscardThenDraw {
                discard,
                draw,
                token: token.map(Box::new),
            }),
        ),
    });
    Ok(())
}

pub(crate) fn finish_discard_then_draw(
    state: &mut GameState,
    context: &ResolutionContext,
    discarded: &[ObjectId],
    draw: u32,
    token: Option<TokenDefinition>,
) {
    for object_id in discarded {
        state.move_object(*object_id, ZoneType::Graveyard);
    }
    state.draw_cards(&context.controller, draw);
    let nonland = discarded
        .iter()
        .filter(|object_id| {
            state
                .objects
                .get(object_id)
                .is_some_and(|card| !card.definition.card_types.contains(&CardType::Land))
        })
        .count() as u32;
    if let Some(token) = token {
        state.enter_together(|state| {
            for _ in 0..nonland {
                create_token(state, &context.controller, token.clone().into());
            }
        });
    }
}

/// CR 111.1: creates the token under `controller`'s control on the
/// battlefield.
pub(super) fn create_token(
    state: &mut GameState,
    controller: &PlayerId,
    definition: CardDefinition,
) {
    let token_id = state.new_object_id();
    let token = CardInstance::new(token_id, controller.clone(), definition);
    state.objects.insert(token_id, token);
    put_on_battlefield(state, token_id, false);
}
