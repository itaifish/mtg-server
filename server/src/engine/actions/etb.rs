use crate::game::ability::{AbilityCost, COLORS};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::AlternativeCostKind;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::effect::extended::{
    ExtendedAnswer, ExtendedEffect, ExtendedValue, NameChoicePurpose, ObjectAction,
};
use crate::game::effect::{TokenDefinition, Value};
use crate::game::event::{
    CopyException, EventModification, GameEvent, PendingTrigger, TriggerEvent,
};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{EndingStep, Phase};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision, LORE_PER_STEP,
};
use crate::game::zone::ZoneType;

use super::ability_cost::can_pay_costs;
use super::card_name::ask_card_name;
use super::creature_type::{ask_creature_type, creature_type_options};
use super::legality::{illegal, OBJECT_NOT_FOUND};
use super::selector::condition_holds;
use super::ActionError;

pub(crate) const DASH_RETURN: &str =
    "Dash: return this permanent to its owner's hand at the beginning of the next end step.";
pub(crate) const WARP_EXILE: &str =
    "Warp: exile this permanent at the beginning of the next end step. You may cast it from exile on a later turn.";
pub(crate) const EVOKE_SACRIFICE: &str =
    "Evoke: when this permanent enters, its controller sacrifices it.";
const NUMBER_PROMPT: &str = "Choose a number";
const COPY_PROMPT: &str = "Choose a land to copy, or none";
const CREATURE_COPY_PROMPT: &str = "Choose a creature card to copy, or none";
const COPY_AT_MOST: u32 = 1;
/// The greatest number the choice offers. The rules set no upper bound.
/// No registered card has a mana value above this one, which a test
/// checks, so a greater number would name no spell without {X}.
pub(crate) const MAX_CHOSEN_NUMBER: u32 = 16;
const COLOR_PROMPT: &str = "Choose a color";
const ONE_COLOR: u32 = 1;
const COLOR_AND_PAYMENT: &str =
    "a permanent that chooses a color and offers a payment as it enters";
const CREATURE_TYPE_AND_PAYMENT: &str =
    "a permanent that chooses a creature type and offers a payment as it enters";
const NUMBER_AND_PAYMENT: &str =
    "a permanent that chooses a number and offers a payment as it enters";
const NAME_AND_PAYMENT: &str =
    "a permanent that chooses a card name and offers a payment as it enters";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Entered,
    /// The object stays where it is until its controller answers
    /// `GameState::pending_decision`.
    AwaitsChoice,
}

/// CR 614.12: applies the replacement effects that change how the object
/// enters, then puts it on the battlefield.
pub(crate) fn enter_battlefield(
    state: &mut GameState,
    object_id: ObjectId,
) -> Result<Entry, ActionError> {
    enter_battlefield_resuming(state, object_id, None)
}

/// CR 110.2a: an effect that tells `controller` to put an object onto the
/// battlefield puts it there under that player's control.
pub(crate) fn enter_battlefield_under(
    state: &mut GameState,
    object_id: ObjectId,
    controller: &str,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    let card = state
        .objects
        .get_mut(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    card.controller = Some(controller.into());
    enter_battlefield_resuming(state, object_id, resume)
}

/// CR 110.2a: `enter_battlefield_under` for an effect that puts the
/// object onto the battlefield tapped when `tapped` is set.
pub(crate) fn enter_battlefield_under_tapped(
    state: &mut GameState,
    object_id: ObjectId,
    controller: &str,
    resume: Option<Continuation>,
    tapped: bool,
) -> Result<Entry, ActionError> {
    let card = state
        .objects
        .get_mut(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    card.controller = Some(controller.into());
    enter_battlefield_with_tapped(state, object_id, resume, tapped)
}

/// Enters a permanent, and resumes `resume` after a payment decision. A
/// token made by a resolving effect passes the work that follows it.
/// CR 608.3a: a permanent spell enters under the control of the spell's
/// controller, which `push_to_stack` set on the card.
pub(crate) fn enter_battlefield_resuming(
    state: &mut GameState,
    object_id: ObjectId,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    enter_battlefield_with_tapped(state, object_id, resume, false)
}

/// CR 614.1c: the permanent enters tapped as part of entering, including
/// when an entry replacement waits on a player's choice.
pub(crate) fn enter_battlefield_resuming_tapped(
    state: &mut GameState,
    object_id: ObjectId,
    resume: Option<Continuation>,
) -> Result<Entry, ActionError> {
    enter_battlefield_with_tapped(state, object_id, resume, true)
}

fn enter_battlefield_with_tapped(
    state: &mut GameState,
    object_id: ObjectId,
    resume: Option<Continuation>,
    mut tapped: bool,
) -> Result<Entry, ActionError> {
    let card = state
        .objects
        .get(&object_id)
        .ok_or_else(|| illegal(OBJECT_NOT_FOUND))?;
    let controller = card.controller().clone();

    let mut payment: Option<Vec<AbilityCost>> = None;
    let mut chooses_name = false;
    let mut chooses_number = false;
    let mut chooses_color = false;
    let mut chooses_creature_type = false;
    let mut copy = None;
    for modification in state.entry_modifications(object_id) {
        match modification {
            EventModification::ChooseCardName => chooses_name = true,
            EventModification::ChooseNumber => chooses_number = true,
            EventModification::ChooseColor => chooses_color = true,
            EventModification::ChooseCreatureType => chooses_creature_type = true,
            EventModification::EntersTapped => tapped = true,
            EventModification::EntersTappedUnless(condition) => {
                if !condition_holds(state, &condition, &controller)? {
                    tapped = true;
                }
            }
            // `put_on_battlefield` adds the counters.
            EventModification::EntersWith { .. } | EventModification::EntersWithValue { .. } => {}
            EventModification::ChooseOrElse { cost, fallback } => match *fallback {
                EventModification::EntersTapped => payment = Some(cost),
                unsupported => return Err(unimplemented_modification(&unsupported)),
            },
            EventModification::EntersAsCopy {
                from,
                extra_subtypes,
            } => copy = Some((from, extra_subtypes, None)),
            EventModification::EntersAsCreatureCopy { from, except } => {
                copy = Some((from, vec![], Some(except)));
            }
            unsupported @ (EventModification::Prevent
            | EventModification::RedirectToZone(_)
            | EventModification::ReplaceWith(_)) => {
                return Err(unimplemented_modification(&unsupported));
            }
        }
    }

    if let Some((from, extra_subtypes, except)) = copy {
        let copied_type = if except.is_some() {
            CardType::Creature
        } else {
            CardType::Land
        };
        let options = copy_options(state, object_id, from, copied_type);
        if !options.is_empty() {
            let waiting = WaitingCopy {
                object_id,
                options,
                extra_subtypes,
                tapped,
                except,
            };
            ask_copy(state, controller, waiting, resume);
            return Ok(Entry::AwaitsChoice);
        }
    }

    if chooses_name {
        if payment.is_some() {
            return Err(ActionError::Unimplemented(NAME_AND_PAYMENT.into()));
        }
        let purpose = NameChoicePurpose::AsEnters {
            object_id,
            tapped,
            then: resume.map(Box::new),
        };
        ask_card_name(state, &controller, purpose, Continuation::after);
        return Ok(Entry::AwaitsChoice);
    }

    if chooses_number {
        if payment.is_some() {
            return Err(ActionError::Unimplemented(NUMBER_AND_PAYMENT.into()));
        }
        state.pending_decision = Some(PendingDecision {
            player_id: controller,
            kind: DecisionKind::ChooseNumber {
                min: 0,
                max: MAX_CHOSEN_NUMBER,
            },
            prompt: NUMBER_PROMPT.into(),
            continuation: Continuation::after(AnswerContinuation::Extended(
                ExtendedAnswer::NumberAsEnters {
                    object_id,
                    tapped,
                    then: resume.map(Box::new),
                },
            )),
        });
        return Ok(Entry::AwaitsChoice);
    }

    if chooses_color {
        if payment.is_some() {
            return Err(ActionError::Unimplemented(COLOR_AND_PAYMENT.into()));
        }
        state.pending_decision = Some(PendingDecision {
            player_id: controller,
            kind: DecisionKind::ChooseMode {
                min: ONE_COLOR,
                max: ONE_COLOR,
                options: COLORS.iter().map(|color| format!("{color:?}")).collect(),
            },
            prompt: COLOR_PROMPT.into(),
            continuation: Continuation::after(AnswerContinuation::Extended(
                ExtendedAnswer::ColorAsEnters {
                    object_id,
                    tapped,
                    then: resume.map(Box::new),
                },
            )),
        });
        return Ok(Entry::AwaitsChoice);
    }

    if chooses_creature_type {
        if payment.is_some() {
            return Err(ActionError::Unimplemented(CREATURE_TYPE_AND_PAYMENT.into()));
        }
        let options = creature_type_options(state, &controller);
        if !options.is_empty() {
            ask_creature_type(state, controller, object_id, options, tapped, resume);
            return Ok(Entry::AwaitsChoice);
        }
    }

    let Some(costs) = payment else {
        put_on_battlefield(state, object_id, tapped);
        return Ok(Entry::Entered);
    };
    // CR 614.12: an effect that puts the permanent onto the battlefield
    // tapped applies whether the cost is paid or not, so nothing is asked.
    if tapped {
        put_on_battlefield(state, object_id, true);
        return Ok(Entry::Entered);
    }

    match can_pay_costs(state, &controller, object_id, &costs) {
        Ok(()) => {
            state.pending_decision = Some(payment_choice(
                controller, object_id, tapped, costs, resume,
            )?);
            Ok(Entry::AwaitsChoice)
        }
        // CR 119.4: a player who cannot pay is not offered the payment.
        Err(ActionError::Illegal(_)) => {
            put_on_battlefield(state, object_id, true);
            Ok(Entry::Entered)
        }
        Err(error) => Err(error),
    }
}

/// CR 110.5b: a permanent enters untapped unless an effect says otherwise.
/// CR 400.7: it is a new object, so nothing from an earlier time on the
/// battlefield stays on it.
pub(crate) fn put_on_battlefield(state: &mut GameState, object_id: ObjectId, tapped: bool) {
    // CR 608.3: a resolving permanent spell enters from the stack. A token
    // that is being created is in no zone and has no cast record.
    let from_zone = state.find_zone(object_id).map(|(zone, _)| zone);
    let was_spell = matches!(from_zone, None | Some(ZoneType::Stack));
    // CR 603.6d: an effect can stop a card from entering the battlefield.
    if let Some(from_zone) = from_zone.filter(|zone| *zone != ZoneType::Stack) {
        if state.entry_from_zone_prohibited(object_id, from_zone) {
            return;
        }
    }
    // CR 614.1a: the object is exiled in place of entering.
    if state.uncast_creature_is_exiled(object_id, from_zone == Some(ZoneType::Stack)) {
        state.move_object(object_id, ZoneType::Exile);
        return;
    }
    let counters = entering_counters(state, object_id);
    let Some(controller) = state
        .objects
        .get(&object_id)
        .map(|card| card.controller().clone())
    else {
        return;
    };
    let tapped = tapped && !state.land_enters_untapped(object_id, &controller);
    state.move_onto_battlefield(object_id, &controller);
    // CR 614.6, 616.1: a replacement effect put the object in another
    // zone, or the object waits for a player to choose a replacement.
    if !state.battlefield.contains(&object_id) {
        return;
    }

    let Some(card) = state.objects.get_mut(&object_id) else {
        return;
    };
    card.tapped = tapped;
    // CR 302.6
    card.summoning_sick = true;
    card.damage_marked = 0;
    card.counters.clear();
    for (counter, count) in counters {
        card.add_counters(counter, count);
    }
    apply_cast_riders(state, object_id, was_spell);
    if tapped {
        state.emit_event(&GameEvent::EnteredTapped {
            object_id,
            controller,
        });
    }
    // CR 714.3a: a Saga gets its first lore counter as it enters, which
    // triggers chapter I.
    if state.is_saga(object_id) {
        state.add_lore_counters(object_id, LORE_PER_STEP);
    }
}

/// CR 614.1c: the counters the object enters with.
fn entering_counters(state: &GameState, object_id: ObjectId) -> Vec<(CounterType, u32)> {
    state
        .entry_modifications(object_id)
        .into_iter()
        .filter_map(|modification| match modification {
            EventModification::EntersWith { counter, count } => Some((counter, count)),
            EventModification::EntersWithValue { counter, count } => {
                Some((counter, entering_value(state, object_id, &count)))
            }
            _ => None,
        })
        .filter(|(_, count)| *count > 0)
        .collect()
}

/// CR 107.3: X is the value chosen as the spell was cast, and 0 for a
/// permanent that was not cast.
fn entering_value(state: &GameState, object_id: ObjectId, value: &Value) -> u32 {
    match value {
        Value::Constant(amount) => *amount,
        Value::X => state.cast_record(object_id).map_or(0, |record| record.x),
        Value::Count(selector) => state
            .objects
            .get(&object_id)
            .and_then(|card| state.select(selector, card.controller()).ok())
            .map_or(0, |matched| {
                u32::try_from(matched.len()).unwrap_or(u32::MAX)
            }),
        // CR 702.44a (sunburst): the colors of mana spent to cast it.
        Value::Extended(ExtendedValue::ColorsOfManaSpent) => {
            state.cast_record(object_id).map_or(0, |record| {
                u32::try_from(record.colors_spent.len()).unwrap_or(u32::MAX)
            })
        }
        Value::Extended(ExtendedValue::IfCastFor { kind, amount }) => {
            state.amount_if_cast_for(object_id, *kind, *amount)
        }
        Value::Extended(ExtendedValue::InstantsAndSorceriesExiledWithSource) => {
            state.cast_record(object_id).map_or(0, |record| {
                u32::try_from(
                    record
                        .exiled_cost_cards
                        .iter()
                        .filter(|card_id| {
                            state.objects.get(card_id).is_some_and(|card| {
                                card.definition.card_types.contains(&CardType::Instant)
                                    || card.definition.card_types.contains(&CardType::Sorcery)
                            })
                        })
                        .count(),
                )
                .unwrap_or(u32::MAX)
            })
        }
        Value::Extended(ExtendedValue::InstantsAndSorceriesCastThisTurn) => {
            state.objects.get(&object_id).map_or(0, |card| {
                state
                    .turn_trackers
                    .instants_and_sorceries_cast_by(card.controller())
            })
        }
        Value::Extended(_) => 0,
    }
}

/// What a permanent gets from the way it was cast.
/// - CR 702.109a (dash): haste, and a return to its owner's hand at the
///   beginning of the next end step.
/// - CR 702.74a (evoke): its controller sacrifices it when it enters.
/// - CR 106.6: haste until end of turn from the mana that paid for it.
fn apply_cast_riders(state: &mut GameState, object_id: ObjectId, was_spell: bool) {
    let Some(record) = state.permanent_cast_record(object_id, was_spell) else {
        return;
    };
    let Some(object) = state.object_epoch(object_id) else {
        return;
    };
    let Some(controller) = state
        .objects
        .get(&object_id)
        .map(|card| card.controller().clone())
    else {
        return;
    };
    let on_this_permanent = |action| {
        ExtendedEffect::OnObjects {
            objects: vec![object],
            action,
        }
        .into()
    };
    // CR 400.7a: an effect on a permanent spell stays on the permanent.
    if record.gains_haste {
        state.add_continuous_effect(ContinuousEffect::new(
            object_id,
            Layer::Ability,
            Duration::UntilEndOfTurn,
            AffectedSelector::Object(object_id),
            Modification::AddKeyword(Keyword::Haste),
        ));
    }
    match record.alternative {
        Some(AlternativeCostKind::Dash) => {
            state.add_continuous_effect(ContinuousEffect::new(
                object_id,
                Layer::Ability,
                Duration::Indefinite,
                AffectedSelector::Object(object_id),
                Modification::AddKeyword(Keyword::Haste),
            ));
            state.continuous_effects.add_delayed_trigger(
                object_id,
                controller,
                TriggerEvent::PhaseStarted {
                    phase: Phase::Ending(EndingStep::End),
                },
                vec![],
                on_this_permanent(ObjectAction::ReturnToHand),
                DASH_RETURN,
            );
        }
        Some(AlternativeCostKind::Evoke) => {
            let is_silent = state.creature_entries_dont_trigger()
                && state
                    .effective_card(object_id)
                    .is_some_and(|card| card.is_creature());
            if !is_silent {
                state.pending_triggers.push(PendingTrigger {
                    source_id: object_id,
                    controller,
                    effect: on_this_permanent(ObjectAction::Sacrifice),
                    needs_targets: false,
                    target_optional: false,
                    description: EVOKE_SACRIFICE.into(),
                });
            }
        }
        Some(AlternativeCostKind::Warp) => {
            state.continuous_effects.add_delayed_trigger(
                object_id,
                controller,
                TriggerEvent::PhaseStarted {
                    phase: Phase::Ending(EndingStep::End),
                },
                vec![],
                on_this_permanent(ObjectAction::Warp),
                WARP_EXILE,
            );
        }
        Some(
            AlternativeCostKind::Escape
            | AlternativeCostKind::Bestow
            | AlternativeCostKind::Sacrifice
            | AlternativeCostKind::Flashback
            | AlternativeCostKind::Impending
            | AlternativeCostKind::Delve
            | AlternativeCostKind::Pitch
            | AlternativeCostKind::Spectacle,
        )
        | None => {}
    }
}

/// CR 707.10d: a copy of a permanent spell becomes a token as it resolves.
/// The token keeps the copy's characteristics, including the ones a
/// casualty copy gave it.
pub(crate) fn become_token_copy(state: &mut GameState, object_id: ObjectId) {
    let Some(card) = state.objects.get(&object_id) else {
        return;
    };
    let definition = card.definition.clone();
    let token = TokenDefinition {
        name: definition.name.clone(),
        card_types: definition.card_types.clone(),
        subtypes: definition.subtypes.clone(),
        colors: definition.colors.clone(),
        power: definition.power,
        toughness: definition.toughness,
        keywords: definition.keywords.clone(),
        abilities: definition.abilities.clone(),
    };
    let mut token_card =
        crate::game::card::CardInstance::new(object_id, card.owner.clone(), definition);
    token_card.controller = card.controller.clone();
    token_card.definition.token_source = Some(token);
    state.objects.insert(object_id, token_card);
}

/// CR 614.12a: the controller may pay `costs` so that the permanent enters
/// untapped.
fn payment_choice(
    player_id: String,
    object_id: ObjectId,
    tapped: bool,
    costs: Vec<AbilityCost>,
    resume: Option<Continuation>,
) -> Result<PendingDecision, ActionError> {
    let prompt = format!("Pay {}?", costs_text(&costs)?);
    Ok(PendingDecision {
        player_id,
        kind: DecisionKind::YesNo,
        prompt,
        continuation: Continuation::after(AnswerContinuation::EnterBattlefield {
            object_id,
            tapped,
            costs,
            then: resume.map(Box::new),
            back_face_up: false,
        }),
    })
}

fn costs_text(costs: &[AbilityCost]) -> Result<String, ActionError> {
    let parts = costs
        .iter()
        .map(|cost| match cost {
            AbilityCost::PayLife(amount) => Ok(format!("{amount} life")),
            unsupported => Err(ActionError::Unimplemented(format!(
                "a prompt for the cost {unsupported:?}"
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(parts.join(" and "))
}

fn unimplemented_modification(modification: &EventModification) -> ActionError {
    ActionError::Unimplemented(format!("the replacement effect {modification:?}"))
}

/// CR 707.2: the lands the entering object may copy. A land card in a
/// graveyard, or a land already on the battlefield. A land that enters at
/// the same time is not there yet (CR 603.6a).
fn copy_options(
    state: &GameState,
    object_id: ObjectId,
    from: ZoneType,
    card_type: CardType,
) -> Vec<ObjectId> {
    let candidates: Vec<ObjectId> = match from {
        ZoneType::Battlefield => state.battlefield.iter().copied().collect(),
        ZoneType::Graveyard => state
            .player_zones
            .values()
            .flat_map(|zones| zones.graveyard.iter().copied())
            .collect(),
        _ => vec![],
    };
    candidates
        .into_iter()
        .filter(|candidate| *candidate != object_id)
        .filter(|candidate| !state.enters_simultaneously(*candidate))
        .filter(|candidate| {
            state
                .effective_card(*candidate)
                .is_some_and(|card| card.card_types.contains(&card_type))
        })
        .collect()
}

/// A permanent that waits for its controller to choose what it copies.
struct WaitingCopy {
    object_id: ObjectId,
    options: Vec<ObjectId>,
    extra_subtypes: Vec<String>,
    tapped: bool,
    except: Option<CopyException>,
}

fn ask_copy(
    state: &mut GameState,
    controller: String,
    waiting: WaitingCopy,
    resume: Option<Continuation>,
) {
    let WaitingCopy {
        object_id,
        options,
        extra_subtypes,
        tapped,
        except,
    } = waiting;
    let prompt = if except.is_some() {
        CREATURE_COPY_PROMPT
    } else {
        COPY_PROMPT
    };
    let names = options
        .iter()
        .filter_map(|option| state.objects.get(option))
        .map(|card| card.definition.name.clone())
        .collect();
    state.pending_decision = Some(PendingDecision {
        player_id: controller,
        kind: DecisionKind::ChooseMode {
            min: 0,
            max: COPY_AT_MOST,
            options: names,
        },
        prompt: prompt.into(),
        continuation: Continuation::after(AnswerContinuation::Extended(
            ExtendedAnswer::CopyAsEnters {
                object_id,
                options,
                extra_subtypes,
                tapped,
                then: resume.map(Box::new),
                except,
            },
        )),
    });
}

/// CR 707.2, 707.3: the copiable values of `copied`, which are the values
/// of the card it copies when it is a copy itself, with `extra_subtypes`.
pub(crate) fn copiable_definition(
    state: &GameState,
    copied: ObjectId,
    extra_subtypes: &[String],
) -> Option<CardDefinition> {
    let mut definition = state.objects.get(&copied)?.definition.clone();
    definition.back_face = None;
    for subtype in extra_subtypes {
        if !definition.subtypes.contains(subtype) {
            definition.subtypes.push(subtype.clone());
        }
    }
    Some(definition)
}

/// CR 707.9b: the copy keeps the exceptions as copiable values.
pub(crate) fn apply_copy_exception(definition: &mut CardDefinition, except: &CopyException) {
    definition.name.clone_from(&except.name);
    definition.power = Some(except.power);
    definition.toughness = Some(except.toughness);
    for subtype in &except.extra_subtypes {
        if !definition.subtypes.contains(subtype) {
            definition.subtypes.push(subtype.clone());
        }
    }
}

#[cfg(test)]
mod tests_controller;
