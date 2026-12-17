use crate::engine::actions::etb::enter_battlefield_under;
use crate::engine::actions::ActionError;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::class_level_counter;
use crate::game::counter::CounterType;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::entry::EntryEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect, ObjectAction, ObjectRef};
use crate::game::effect::toolbox::{ToolboxEffect, ToolboxStep};
use crate::game::effect::{
    target_requirements, Effect, PlayerSpec, TargetSpec, TokenDefinition, TokenSource, Value,
};
use crate::game::event::{PendingTrigger, TriggerEvent};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    lore_counter, AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

use super::super::decision::object_names;
use super::super::refs::{referenced_objects, referenced_players, target_object};
use super::super::tokens::create_tokens_for;
use super::continuation;

const PROLIFERATE_PROMPT: &str =
    "Proliferate: choose any number of permanents and players to give another counter of each kind";
const RING_BEARER_PROMPT: &str = "The Ring tempts you: choose a creature as your Ring-bearer";
const RITUAL_LOOKED_PREFIX: &str = "You looked at: ";
const RITUAL_SACRIFICE_PROMPT: &str = ". You may sacrifice a creature";
const RITUAL_PUT_PROMPT: &str = "You may put a creature card with mana value ";
const RITUAL_PUT_SUFFIX: &str = " or less onto the battlefield";
const MAY_SACRIFICE_PROMPT: &str = "You may sacrifice a creature";
const SACRIFICE_AT_END_OF_COMBAT: &str = "Sacrifice the blocking creature at end of combat.";
const NAME_SEPARATOR: &str = ", ";
/// The mark of a named counter that records a choice or a link and is not
/// a counter of CR 122.
const MARKER_SEPARATOR: char = ':';
const NO_OBJECT: u32 = 0;
const ONE: u32 = 1;

/// Effects of the Chord Toolbox deck.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ToolboxEffect,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match effect {
        ToolboxEffect::ReturnSourceFromGraveyard { counter, epoch } => {
            return_source(state, counter.as_ref(), *epoch, context, work, completion)?;
        }
        ToolboxEffect::ReturnToBattlefield { targets } => {
            let mut effects = vec![];
            for target in targets {
                for card_id in referenced_objects(state, target, context)? {
                    effects.push(ToolboxEffect::ReturnCard { card_id }.into());
                }
            }
            work.push(EntryEffect::Together { effects }.into());
        }
        ToolboxEffect::ReturnCard { card_id } => {
            if is_in_zone(state, *card_id, ZoneType::Graveyard) {
                enter(state, *card_id, context, work, completion)?;
            }
        }
        ToolboxEffect::Proliferate => ask_proliferate(state, context, work, completion),
        ToolboxEffect::RingTemptsYou => ring_tempts(state, context, work, completion),
        ToolboxEffect::SacrificeAtEndOfCombat { creature } => {
            sacrifice_at_end_of_combat(state, creature, context);
        }
        ToolboxEffect::BirthingRitual { look } => {
            birthing_ritual(state, *look, context, work, completion);
        }
        ToolboxEffect::MaySacrificeCreature { then, description } => {
            let step = ToolboxStep::SacrificeForTrigger {
                then: then.clone(),
                description: description.clone(),
            };
            let creatures = creatures_of(state, &context.controller);
            if !creatures.is_empty() {
                ask(
                    state,
                    (NO_OBJECT, ONE),
                    creatures,
                    MAY_SACRIFICE_PROMPT.into(),
                    step,
                    (context, work, completion),
                );
            }
        }
        ToolboxEffect::TokenThenMill { token, subtype } => {
            work.push(
                ToolboxEffect::MillThenRepeat {
                    token: token.clone(),
                    subtype: subtype.clone(),
                }
                .into(),
            );
            work.push(Effect::CreateToken {
                token: TokenSource::Defined(token.clone()),
                count: Value::Constant(ONE),
                player: PlayerSpec::Controller,
            });
        }
        ToolboxEffect::MillThenRepeat { token, subtype } => {
            mill_then_repeat(state, token, subtype, context, work);
        }
        ToolboxEffect::LoseLifePerCreatureCardInGraveyard { player } => {
            let amount = state.creature_cards_in_graveyard(&context.controller);
            for player_id in referenced_players(state, player, context) {
                state.lose_life(&player_id, amount);
            }
        }
        ToolboxEffect::ExileLinked { target } => {
            for object_id in referenced_objects(state, target, context)? {
                if !state.battlefield.contains(&object_id) {
                    continue;
                }
                state.move_object(object_id, ZoneType::Exile);
                // CR 607.2a: the link exists while the source stays on the
                // battlefield. A token that left is gone (CR 111.8).
                let linked = state.exile.contains(&object_id)
                    && state.battlefield.contains(&context.source_id);
                if linked {
                    state.link_exiled_with(context.source_id, object_id);
                }
            }
        }
        ToolboxEffect::TokenForExiled { token } => {
            token_for_exiled(state, token, context, work, completion)?;
        }
        ToolboxEffect::Answered { step, chosen } => {
            answered(state, step, chosen, context, work, completion)?;
        }
    }
    Ok(())
}

fn is_in_zone(state: &GameState, object_id: ObjectId, zone: ZoneType) -> bool {
    state
        .find_zone(object_id)
        .is_some_and(|(found, _)| found == zone)
}

fn enter(
    state: &mut GameState,
    card: ObjectId,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    enter_battlefield_under(state, card, &context.controller, Some(resume)).map(|_| ())
}

/// CR 400.7: the card returns only while it is the object that the
/// ability's source became in the graveyard.
fn return_source(
    state: &mut GameState,
    counter: Option<&CounterType>,
    epoch: Option<u64>,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let card_id = context.source_id;
    let same_object = state.objects.get(&card_id).is_some_and(|card| {
        epoch.is_none_or(|epoch| card.zone_timestamp == epoch) && !card.is_token()
    });
    if !same_object || !is_in_zone(state, card_id, ZoneType::Graveyard) {
        return Ok(());
    }
    let Some(owner) = state.objects.get(&card_id).map(|card| card.owner.clone()) else {
        return Ok(());
    };
    if let Some(counter) = counter {
        work.push(Effect::AddCounters {
            target: TargetSpec::Source,
            counter: counter.clone(),
            count: Value::Constant(ONE),
        });
    }
    let resume = Continuation::effects(context.clone(), work.to_vec(), completion.clone());
    enter_battlefield_under(state, card_id, &owner, Some(resume)).map(|_| ())
}

fn creatures_of(state: &GameState, player_id: &str) -> Vec<SpellTarget> {
    state
        .effective_permanents()
        .into_iter()
        .filter(|(object_id, effective)| {
            effective.is_creature()
                && state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == player_id)
        })
        .map(|(object_id, _)| SpellTarget::Object(object_id))
        .collect()
}

/// The parts of a resolution that a decision carries.
type Resolution<'a> = (
    &'a ResolutionContext,
    &'a [Effect],
    &'a ResolutionCompletion,
);

fn ask(
    state: &mut GameState,
    (min, max): (u32, u32),
    legal: Vec<SpellTarget>,
    prompt: String,
    step: ToolboxStep,
    (context, work, completion): Resolution,
) {
    state.pending_decision = Some(PendingDecision {
        player_id: context.controller.clone(),
        kind: DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            reveal_hidden: true,
            allow_repeats: false,
        },
        prompt,
        continuation: continuation(
            context,
            work,
            completion,
            AnswerContinuation::Extended(ExtendedAnswer::Toolbox(step)),
        ),
    });
}

fn is_marker(counter: &CounterType) -> bool {
    *counter == class_level_counter()
        || matches!(counter, CounterType::Named(name) if name.contains(MARKER_SEPARATOR))
}

/// CR 701.34a: the kinds of counter on the permanent.
fn counter_kinds(state: &GameState, object_id: ObjectId) -> Vec<CounterType> {
    let Some(card) = state.objects.get(&object_id) else {
        return vec![];
    };
    let mut kinds: Vec<CounterType> = vec![];
    for entry in &card.counters {
        let counted = entry.count > 0 && !is_marker(&entry.counter_type);
        if counted && !kinds.contains(&entry.counter_type) {
            kinds.push(entry.counter_type.clone());
        }
    }
    let printed = [
        (CounterType::Loyalty, card.loyalty_counters),
        (CounterType::Defense, card.defense_counters),
    ];
    for (kind, count) in printed {
        if count > 0 && !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    kinds
}

fn ask_proliferate(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    let players = state
        .players
        .iter()
        .filter(|player| state.living_turn_order.contains(&player.id))
        .filter(|player| player.poison_counters > 0 || player.energy > 0)
        .map(|player| SpellTarget::Player(player.id.clone()));
    let permanents = state
        .battlefield
        .iter()
        .filter(|object_id| !counter_kinds(state, **object_id).is_empty())
        .map(|object_id| SpellTarget::Object(*object_id));
    let legal: Vec<SpellTarget> = players.chain(permanents).collect();
    if legal.is_empty() {
        return;
    }
    let max = u32::try_from(legal.len()).unwrap_or(u32::MAX);
    ask(
        state,
        (NO_OBJECT, max),
        legal,
        PROLIFERATE_PROMPT.into(),
        ToolboxStep::Proliferate,
        (context, work, completion),
    );
}

fn proliferate(state: &mut GameState, chosen: &[SpellTarget]) {
    for target in chosen {
        match target {
            SpellTarget::Player(player_id) => {
                if let Some(player) = state.get_player_mut(player_id) {
                    if player.poison_counters > 0 {
                        player.poison_counters += ONE;
                    }
                    if player.energy > 0 {
                        player.energy += ONE;
                    }
                }
            }
            SpellTarget::Object(object_id) => {
                for kind in counter_kinds(state, *object_id) {
                    if kind == lore_counter() {
                        state.add_lore_counters(*object_id, ONE);
                    } else {
                        state.put_counters(*object_id, kind, ONE);
                    }
                }
            }
        }
    }
}

/// CR 701.54a: the player chooses a creature they control as Ring-bearer.
fn ring_tempts(
    state: &mut GameState,
    context: &ResolutionContext,
    work: &[Effect],
    completion: &ResolutionCompletion,
) {
    state.tempt_with_ring(&context.controller);
    let creatures = creatures_of(state, &context.controller);
    match creatures.as_slice() {
        [] => {}
        [SpellTarget::Object(only)] => state.set_ring_bearer(&context.controller, *only),
        _ => ask(
            state,
            (ONE, ONE),
            creatures,
            RING_BEARER_PROMPT.into(),
            ToolboxStep::RingBearer,
            (context, work, completion),
        ),
    }
}

fn sacrifice_at_end_of_combat(
    state: &mut GameState,
    creature: &ObjectRef,
    context: &ResolutionContext,
) {
    let ObjectRef::Bound(creature) = creature else {
        return;
    };
    let Some(object) = state.object_epoch(*creature) else {
        return;
    };
    if !state.battlefield.contains(creature) {
        return;
    }
    state.continuous_effects.add_delayed_trigger(
        context.source_id,
        context.controller.clone(),
        TriggerEvent::PhaseStarted {
            phase: Phase::Combat(CombatStep::EndOfCombat),
        },
        vec![],
        ExtendedEffect::OnObjects {
            objects: vec![object],
            action: ObjectAction::Sacrifice,
        }
        .into(),
        SACRIFICE_AT_END_OF_COMBAT,
    );
}

fn top_of_library(state: &GameState, player_id: &str, count: u32) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .library
                .iter()
                .rev()
                .take(usize::try_from(count).unwrap_or(usize::MAX))
                .copied()
                .collect()
        })
        .unwrap_or_default()
}

fn birthing_ritual(
    state: &mut GameState,
    look: u32,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    let looked = top_of_library(state, &context.controller, look);
    let creatures = creatures_of(state, &context.controller);
    if creatures.is_empty() {
        work.push(ControlEffect::BottomInRandomOrder { cards: looked }.into());
        return;
    }
    let prompt = format!(
        "{RITUAL_LOOKED_PREFIX}{}{RITUAL_SACRIFICE_PROMPT}",
        object_names(state, &looked).join(NAME_SEPARATOR)
    );
    ask(
        state,
        (NO_OBJECT, ONE),
        creatures,
        prompt,
        ToolboxStep::RitualSacrifice { looked },
        (context, work, completion),
    );
}

/// "X is 1 plus the sacrificed creature's mana value": the creature cards
/// among the cards looked at that X allows.
fn ritual_sacrifice(
    state: &mut GameState,
    looked: &[ObjectId],
    chosen: &[SpellTarget],
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) {
    work.push(
        ControlEffect::BottomInRandomOrder {
            cards: looked.to_vec(),
        }
        .into(),
    );
    let Some(creature) = chosen.iter().cloned().find_map(target_object) else {
        return;
    };
    let limit = state.mana_value(creature).saturating_add(ONE);
    state.sacrifice(&context.controller, creature);
    if state.battlefield.contains(&creature) {
        return;
    }
    let legal: Vec<SpellTarget> = looked
        .iter()
        .copied()
        .filter(|card| is_in_zone(state, *card, ZoneType::Library))
        .filter(|card| {
            state
                .effective_card(*card)
                .is_some_and(|effective| effective.card_types.contains(&CardType::Creature))
                && state.mana_value(*card) <= limit
        })
        .map(SpellTarget::Object)
        .collect();
    if legal.is_empty() {
        return;
    }
    ask(
        state,
        (NO_OBJECT, ONE),
        legal,
        format!("{RITUAL_PUT_PROMPT}{limit}{RITUAL_PUT_SUFFIX}"),
        ToolboxStep::RitualPut,
        (context, work, completion),
    );
}

fn mill_then_repeat(
    state: &mut GameState,
    token: &TokenDefinition,
    subtype: &str,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
) {
    let Some(top) = top_of_library(state, &context.controller, ONE)
        .first()
        .copied()
    else {
        return;
    };
    state.send_to_graveyard(top);
    let milled_subtype = is_in_zone(state, top, ZoneType::Graveyard)
        && state
            .effective_card(top)
            .is_some_and(|card| card.subtypes.iter().any(|found| found == subtype));
    if !milled_subtype {
        return;
    }
    state.put_counters(context.source_id, CounterType::Loyalty, ONE);
    work.push(
        ToolboxEffect::TokenThenMill {
            token: Box::new(token.clone()),
            subtype: subtype.into(),
        }
        .into(),
    );
}

fn token_for_exiled(
    state: &mut GameState,
    token: &TokenDefinition,
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    let Some(card) = state.take_released_exile(context.source_id) else {
        return Ok(());
    };
    if state.has_released_exile(context.source_id) {
        work.push(
            ToolboxEffect::TokenForExiled {
                token: Box::new(token.clone()),
            }
            .into(),
        );
    }
    let Some(owner) = state.objects.get(&card).map(|exiled| exiled.owner.clone()) else {
        return Ok(());
    };
    let size = i32::try_from(state.mana_value(card)).unwrap_or(i32::MAX);
    let sized = TokenDefinition {
        power: Some(size),
        toughness: Some(size),
        ..token.clone()
    };
    create_tokens_for(
        state,
        &TokenSource::Defined(Box::new(sized)),
        &[owner],
        context,
        work,
        completion,
    )
}

fn answered(
    state: &mut GameState,
    step: &ToolboxStep,
    chosen: &[SpellTarget],
    context: &ResolutionContext,
    work: &mut Vec<Effect>,
    completion: &ResolutionCompletion,
) -> Result<(), ActionError> {
    match step {
        ToolboxStep::Proliferate => proliferate(state, chosen),
        ToolboxStep::RingBearer => {
            if let Some(creature) = chosen.iter().cloned().find_map(target_object) {
                state.set_ring_bearer(&context.controller, creature);
            }
        }
        ToolboxStep::RitualSacrifice { looked } => {
            ritual_sacrifice(state, looked, chosen, context, work, completion);
        }
        ToolboxStep::RitualPut => {
            let card = chosen
                .iter()
                .cloned()
                .find_map(target_object)
                .filter(|card| is_in_zone(state, *card, ZoneType::Library));
            if let Some(card) = card {
                enter(state, card, context, work, completion)?;
            }
        }
        ToolboxStep::SacrificeForTrigger { then, description } => {
            let Some(creature) = chosen.iter().cloned().find_map(target_object) else {
                return Ok(());
            };
            state.sacrifice(&context.controller, creature);
            if state.battlefield.contains(&creature) {
                return Ok(());
            }
            // CR 603.12: the reflexive trigger chooses its targets as it
            // goes on the stack.
            state.pending_triggers.push(PendingTrigger {
                source_id: context.source_id,
                controller: context.controller.clone(),
                effect: (**then).clone(),
                needs_targets: !target_requirements(then).is_empty(),
                target_optional: false,
                description: description.clone(),
            });
        }
    }
    Ok(())
}
