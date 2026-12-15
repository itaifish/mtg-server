use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{
    effect_as_cast, AdditionalCost, CastChoice, CastRequest, CastWay, CastingRules, CostComponent,
    ModeEffect, Modes,
};
use crate::game::continuous::CastRecord;
use crate::game::effect::extended::{bind_x_in_kinds, ExtendedAnswer};
use crate::game::effect::target_requirements;
use crate::game::event::GameEvent;
#[cfg(test)]
use crate::game::mana::SymbolPayment;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

use super::legality::{
    castable_ways, check_targets_from, illegal, legal_targets, validate_player, ILLEGAL_TARGET,
    NOT_ENOUGH_LIFE, NO_MANA_COST,
};
use super::{check_state_and_triggers, ActionError};

mod cost;
#[cfg(test)]
mod tests_x;

#[cfg(test)]
pub(crate) use cost::{NOT_ENOUGH_MANA, UNEQUAL_X};

use cost::{
    automatic_payment, colors_spent, life_paid_symbols, pool_total, total_cost,
    without_life_paid_symbols, x_value, PHYREXIAN_LIFE,
};

pub(crate) const WAY_NOT_AVAILABLE: &str = "the card can't be cast that way now";
pub(crate) const INVALID_MODES: &str = "the chosen modes are not a legal choice for this spell";
pub(crate) const INVALID_OPTIONAL_COST: &str = "the card has no such optional cost";
pub(crate) const INVALID_COST_OBJECTS: &str = "the cards chosen for the cost can't pay it";
pub(crate) const TOO_MANY_TARGETS: &str = "a mode has more targets than it allows";
const WRONG_CAST_ANSWER: &str = "the answer does not fit the choice of the spell being cast";
pub(crate) const FUSE_ONLY_FROM_HAND: &str = "both halves can be cast together only from the hand";

/// CR 709.3: the cost of a split card cast with the chosen modes.
fn mode_cost(rules: &CastingRules, chosen: &[u32]) -> Option<ManaCost> {
    if rules.mode_costs.is_empty() {
        return None;
    }
    let mut cost = ManaCost { symbols: vec![] };
    for index in chosen {
        let part = rules.mode_costs.get(*index as usize)?;
        cost.symbols.extend(part.symbols.iter().copied());
    }
    Some(cost)
}

/// CR 601.2b: a spell is cast for one cost.
const ONE_WAY: u32 = 1;
const MANA_COST_LABEL: &str = "Mana cost";
const WAY_PROMPT: &str = "Choose how to cast the spell";
const MODE_PROMPT: &str = "Choose the modes of the spell";
const OPTIONAL_COST_PROMPT: &str = "Choose the optional costs to pay";
const COST_OBJECTS_PROMPT: &str = "Choose the cards to exile for the cost";
const X_PROMPT: &str = "Choose the value of X";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CastProgress {
    /// The spell is on the stack.
    Cast,
    /// The game waits on `GameState::pending_decision` for the next choice
    /// of the caster.
    AwaitsChoice,
}

/// CR 601.2: casts the card for its mana cost, with one payment per symbol
/// of the cost. A card that gives its caster a choice (an alternative
/// cost, modes, an optional cost) asks for it with a decision. The tests
/// cast most spells this way.
#[cfg(test)]
pub fn cast_spell(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    mana_payment: &[SymbolPayment],
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            payment: Some(mana_payment.to_vec()),
            targets: Some(targets),
            ..Default::default()
        },
    )
}

/// CR 601.2: casts a spell with the choices in `request`. The engine asks
/// for each choice that is missing with a decision, and then pays the cost
/// from the mana pool of the caster.
pub fn cast_spell_with(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let progress = advance_cast(state, player_id, request)?;
    state.record_action();
    if progress == CastProgress::Cast {
        check_state_and_triggers(state);
    }
    Ok(())
}

pub(super) fn answer_cast_choice(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    choice: CastChoice,
    answer: DecisionAnswer,
) -> Result<CastProgress, ActionError> {
    match (choice, answer) {
        (CastChoice::Way { ways }, DecisionAnswer::Modes(indexes)) => {
            request.way = indexes
                .first()
                .and_then(|index| ways.get(*index as usize))
                .copied();
        }
        (CastChoice::Modes, DecisionAnswer::Modes(indexes)) => request.modes = Some(indexes),
        (CastChoice::OptionalCosts { indexes }, DecisionAnswer::Modes(chosen)) => {
            request.optional_costs = Some(
                chosen
                    .iter()
                    .filter_map(|position| indexes.get(*position as usize))
                    .copied()
                    .collect(),
            );
        }
        (CastChoice::CostObjects, DecisionAnswer::Objects(targets)) => {
            request.cost_objects = Some(object_ids(&targets));
        }
        (CastChoice::X, DecisionAnswer::Number(x)) => request.x = Some(x),
        (CastChoice::ModeTargets, DecisionAnswer::Objects(targets)) => {
            request.mode_targets.push(targets);
        }
        _ => return Err(illegal(WRONG_CAST_ANSWER)),
    }
    advance_cast(state, player_id, request)
}

/// CR 601.2: makes the choices of the cast in order (601.2b to 601.2d),
/// works out the total cost (601.2f), pays it (601.2h), and puts the spell
/// on the stack. Nothing changes before every choice is made and checked,
/// so an illegal cast leaves the game as it was (CR 730.1).
pub(crate) fn advance_cast(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
) -> Result<CastProgress, ActionError> {
    let object_id = request.object_id;
    let ways = castable_ways(state, player_id, object_id)?;
    let definition = state
        .objects
        .get(&object_id)
        .map(|card| card.definition.clone())
        .unwrap_or_default();
    let rules = &definition.casting;

    // CR 601.2b: the alternative cost, the modes, and the optional costs.
    let way = match request.way {
        Some(way) if ways.contains(&way) => way,
        Some(_) => return Err(illegal(WAY_NOT_AVAILABLE)),
        None if ways.len() == 1 => ways[0],
        None => return ask_way(state, player_id, request, &definition, ways),
    };
    request.way = Some(way);

    let chosen_modes = match (&rules.modes, &request.modes) {
        (None, _) => vec![],
        (Some(modes), Some(chosen)) => {
            check_modes(modes, chosen)?;
            check_fuse_zone(state, rules, object_id, chosen)?;
            Modes::in_printed_order(chosen)
        }
        (Some(modes), None) => return ask_modes(state, player_id, request, modes),
    };

    let optional: Vec<u32> = (0..)
        .zip(&rules.additional_costs)
        .filter(|(_, cost)| cost.optional)
        .map(|(index, _)| index)
        .collect();
    let optional_costs = match &request.optional_costs {
        Some(chosen) if chosen.iter().all(|index| optional.contains(index)) => chosen.clone(),
        Some(_) => return Err(illegal(INVALID_OPTIONAL_COST)),
        None if optional.is_empty() => vec![],
        None => return ask_optional_costs(state, player_id, request, rules, optional),
    };

    let paid_costs: Vec<&AdditionalCost> = (0..)
        .zip(&rules.additional_costs)
        .filter(|(index, cost)| !cost.optional || optional_costs.contains(index))
        .map(|(_, cost)| cost)
        .collect();
    let alternative = match way {
        CastWay::Normal => None,
        CastWay::Alternative(index) => rules.alternative_costs.get(index),
    };
    let components: Vec<&CostComponent> = alternative
        .iter()
        .flat_map(|cost| &cost.components)
        .chain(paid_costs.iter().flat_map(|cost| &cost.components))
        .collect();

    let exiled_count: u32 = components
        .iter()
        .map(|component| match component {
            CostComponent::ExileOtherCardsFromGraveyard(count) => *count,
            CostComponent::PayLife(_) => 0,
        })
        .sum();
    let cost_objects = match &request.cost_objects {
        Some(objects) => {
            check_cost_objects(state, player_id, object_id, objects, exiled_count)?;
            objects.clone()
        }
        None if exiled_count == 0 => vec![],
        None => return ask_cost_objects(state, player_id, request, exiled_count),
    };

    let free_from_exile = state.may_cast_free_from_exile(player_id, object_id);
    let mut base = if free_from_exile {
        ManaCost { symbols: vec![] }
    } else {
        match alternative {
            Some(cost) => cost.mana.clone(),
            None => mode_cost(rules, &chosen_modes)
                .or_else(|| definition.mana_cost.clone())
                .ok_or_else(|| illegal(NO_MANA_COST))?,
        }
    };
    for cost in &paid_costs {
        if let Some(mana) = &cost.mana {
            base.symbols.extend(mana.symbols.iter().copied());
        }
    }

    // A cast that asked a decision pays from the mana pool, since the
    // payment sent with the action was made before the choice.
    let explicit = request.payment.clone().filter(|_| !request.asked);
    let has_x = base.symbols.contains(&ManaSymbol::X);
    let announced_x = match &explicit {
        Some(payment) => x_value(&base, payment)?,
        None => request.x,
    };
    let x = match announced_x {
        _ if !has_x => 0,
        Some(x) => x,
        None => return ask_x(state, player_id, request, &base),
    };

    // CR 601.2c
    let (effect, targets) = match &rules.modes {
        None => (
            effect_as_cast(definition.spell_effect.as_ref(), None, &[], &[], x),
            request.targets.clone().unwrap_or_default(),
        ),
        Some(modes) => {
            let Some(per_mode) =
                mode_targets(state, player_id, &mut request, modes, &chosen_modes, x)?
            else {
                return Ok(CastProgress::AwaitsChoice);
            };
            let counts: Vec<usize> = per_mode.iter().map(Vec::len).collect();
            (
                effect_as_cast(None, Some(modes), &chosen_modes, &counts, x),
                per_mode.concat(),
            )
        }
    };
    let requirements = effect.as_ref().map(target_requirements).unwrap_or_default();
    check_targets_from(state, player_id, Some(object_id), &requirements, &targets)?;

    // CR 601.2f, 601.2g
    let purpose = state.spell_purpose(object_id);
    let pool = state
        .get_player(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .clone();
    let (total, payments) = match explicit {
        Some(payments) => {
            let life_symbols = life_paid_symbols(&base, &payments);
            let total = total_cost(state, player_id, &definition, &base, x, life_symbols);
            (total, payments)
        }
        None => {
            let total = total_cost(state, player_id, &definition, &base, x, 0);
            let payments = automatic_payment(&pool, &total, x, &purpose)?;
            let life_symbols = life_paid_symbols(&total, &payments);
            if life_symbols == 0 {
                (total, payments)
            } else {
                let total = total_cost(state, player_id, &definition, &base, x, life_symbols);
                let payments = automatic_payment(&pool, &total, x, &purpose)?;
                (total, payments)
            }
        }
    };

    let life: u32 = life_paid_symbols(&total, &payments) * PHYREXIAN_LIFE
        + components
            .iter()
            .map(|component| match component {
                CostComponent::PayLife(amount) => *amount,
                CostComponent::ExileOtherCardsFromGraveyard(_) => 0,
            })
            .sum::<u32>();
    if !state.can_pay_life(player_id, life) {
        return Err(illegal(NOT_ENOUGH_LIFE));
    }

    // CR 601.2h
    let (mana_cost, mana_payments) = without_life_paid_symbols(&total, &payments);
    let spent_restrictions = state
        .get_player_mut(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .try_pay_for(&mana_cost, &mana_payments, &purpose)
        .map_err(|error| ActionError::Illegal(error.to_string()))?;
    state.pay_life(player_id, life);
    for card in cost_objects {
        state.move_object(card, ZoneType::Exile);
    }

    // CR 601.2a
    let mut entry = StackEntry::spell(object_id, player_id, targets, x);
    entry.mode_choices = chosen_modes;
    state.push_to_stack(entry);
    state.record_cast(
        object_id,
        CastRecord {
            caster: player_id.to_string(),
            way,
            alternative: alternative.map(|cost| cost.kind),
            optional_costs,
            x,
            colors_spent: colors_spent(&payments),
            effect,
            gains_haste: spent_restrictions
                .iter()
                .any(|restriction| restriction.grants_haste(&purpose)),
            permanent_epoch: None,
        },
    );

    // CR 601.2i
    let is_creature = definition.card_types.contains(&CardType::Creature);
    state.record_spell_cast(player_id, is_creature);
    state.emit_event(&GameEvent::SpellCast {
        object_id,
        controller: player_id.to_string(),
    });

    // CR 117.3c: the caster receives priority, and a new round of passes
    // starts.
    state.players_passed.clear();
    Ok(CastProgress::Cast)
}

/// The total cost to cast the card that way with X as zero, for a list of
/// legal actions. `None` if the card cannot be cast that way.
pub(crate) fn cost_to_cast(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
) -> Option<ManaCost> {
    let definition = &state.objects.get(&object_id)?.definition;
    let mut base = if state.may_cast_free_from_exile(player_id, object_id) {
        ManaCost { symbols: vec![] }
    } else {
        match way {
            CastWay::Normal => definition.mana_cost.clone()?,
            CastWay::Alternative(index) => definition
                .casting
                .alternative_costs
                .get(index)?
                .mana
                .clone(),
        }
    };
    for cost in &definition.casting.additional_costs {
        if let (false, Some(mana)) = (cost.optional, &cost.mana) {
            base.symbols.extend(mana.symbols.iter().copied());
        }
    }
    Some(total_cost(state, player_id, definition, &base, 0, 0))
}

/// CR 700.2: the count of modes is in range, each exists, and none is
/// chosen twice.
pub(super) fn check_fuse_zone(
    state: &GameState,
    rules: &CastingRules,
    object_id: ObjectId,
    chosen: &[u32],
) -> Result<(), ActionError> {
    let fused = rules
        .fused_mode
        .is_some_and(|fused| chosen.contains(&fused));
    let from_hand = state
        .find_zone(object_id)
        .is_some_and(|(zone, _)| zone == ZoneType::Hand);
    if fused && !from_hand {
        return Err(illegal(FUSE_ONLY_FROM_HAND));
    }
    Ok(())
}

fn check_modes(modes: &Modes, chosen: &[u32]) -> Result<(), ActionError> {
    let count = u32::try_from(chosen.len()).unwrap_or(u32::MAX);
    let ordered = Modes::in_printed_order(chosen);
    let has_repeat = ordered.windows(2).any(|pair| pair[0] == pair[1]);
    let all_exist = chosen
        .iter()
        .all(|index| (*index as usize) < modes.options.len());
    if count < modes.min || count > modes.max || has_repeat || !all_exist {
        return Err(illegal(INVALID_MODES));
    }
    Ok(())
}

/// CR 702.138a: the right number of different cards, all in the caster's
/// graveyard, and none of them the spell itself.
fn check_cost_objects(
    state: &GameState,
    player_id: &str,
    spell: ObjectId,
    objects: &[ObjectId],
    count: u32,
) -> Result<(), ActionError> {
    let graveyard = state
        .player_zones
        .get(player_id)
        .map(|zones| zones.graveyard.as_slice())
        .unwrap_or_default();
    let all_valid = objects.iter().enumerate().all(|(position, card)| {
        *card != spell && graveyard.contains(card) && !objects[..position].contains(card)
    });
    if objects.len() != count as usize || !all_valid {
        return Err(illegal(INVALID_COST_OBJECTS));
    }
    Ok(())
}

/// CR 601.2c: the targets of each chosen mode, in printed order. `None`
/// means the game now waits on a decision for the next mode's targets.
///
/// Targets that came with the request are split between the modes. With
/// none, each mode that has targets asks for them.
fn mode_targets(
    state: &mut GameState,
    player_id: &str,
    request: &mut CastRequest,
    modes: &Modes,
    chosen: &[u32],
    x: u32,
) -> Result<Option<Vec<Vec<SpellTarget>>>, ActionError> {
    let chosen_modes: Vec<&ModeEffect> = chosen
        .iter()
        .filter_map(|index| modes.options.get(*index as usize))
        .map(|mode| &mode.effect)
        .collect();
    let needs_no_targets = chosen_modes
        .iter()
        .all(|mode| mode.fixed_target_count() == Some(0));
    let given = request
        .targets
        .as_ref()
        .filter(|_| request.mode_targets.is_empty() && !request.asked)
        .filter(|targets| !targets.is_empty() || needs_no_targets);

    let per_mode = match given {
        Some(targets) => modes.split_targets(chosen, targets).map_err(illegal)?,
        None => {
            while request.mode_targets.len() < chosen_modes.len() {
                let mode = chosen_modes[request.mode_targets.len()];
                match mode_target_decision(state, player_id, mode, x)? {
                    Some((kind, prompt)) => {
                        let choice = CastChoice::ModeTargets;
                        ask(state, player_id, request.clone(), choice, kind, prompt);
                        return Ok(None);
                    }
                    None => request.mode_targets.push(vec![]),
                }
            }
            request.mode_targets.clone()
        }
    };

    let within_limits = chosen_modes
        .iter()
        .zip(&per_mode)
        .all(|(mode, targets)| match mode {
            ModeEffect::Fixed(_) => true,
            ModeEffect::PerTarget { limit, .. } => targets.len() <= limit.max(x) as usize,
        });
    if !within_limits {
        return Err(illegal(TOO_MANY_TARGETS));
    }
    Ok(Some(per_mode))
}

/// The decision that asks for the targets of one mode, or `None` for a
/// mode that takes none now. A mode with a target that has no legal choice
/// cannot be cast (CR 601.2c).
fn mode_target_decision(
    state: &GameState,
    player_id: &str,
    mode: &ModeEffect,
    x: u32,
) -> Result<Option<(DecisionKind, String)>, ActionError> {
    let (effect, limit) = match mode {
        ModeEffect::Fixed(effect) => (effect, None),
        ModeEffect::PerTarget { limit, effect } => (effect, Some(limit.max(x))),
    };
    let mut legal: Vec<SpellTarget> = vec![];
    let mut required = 0;
    for mut kinds in target_requirements(effect) {
        bind_x_in_kinds(&mut kinds, x);
        let candidates = legal_targets(state, player_id, &kinds);
        if candidates.is_empty() && limit.is_none() {
            return Err(illegal(ILLEGAL_TARGET));
        }
        required += 1;
        for target in candidates {
            if !legal.contains(&target) {
                legal.push(target);
            }
        }
    }

    let available = u32::try_from(legal.len()).unwrap_or(u32::MAX);
    let (min, max) = match limit {
        None => (required, required),
        Some(limit) => (0, limit.min(available)),
    };
    if max == 0 {
        return Ok(None);
    }
    Ok(Some((
        DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            reveal_hidden: false,
            // One object can be the target of two different requirements.
            allow_repeats: limit.is_none(),
        },
        format!("Choose between {min} and {max} target(s)"),
    )))
}

fn ask_way(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    definition: &CardDefinition,
    ways: Vec<CastWay>,
) -> Result<CastProgress, ActionError> {
    let options = ways
        .iter()
        .filter_map(|way| match way {
            CastWay::Normal => definition
                .mana_cost
                .as_ref()
                .map(|cost| format!("{MANA_COST_LABEL} {cost}")),
            CastWay::Alternative(index) => definition
                .casting
                .alternative_costs
                .get(*index)
                .map(|cost| format!("{} {}", cost.kind.label(), cost.mana)),
        })
        .collect();
    let kind = DecisionKind::ChooseMode {
        min: ONE_WAY,
        max: ONE_WAY,
        options,
    };
    Ok(ask(
        state,
        player_id,
        request,
        CastChoice::Way { ways },
        kind,
        WAY_PROMPT.into(),
    ))
}

fn ask_modes(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    modes: &Modes,
) -> Result<CastProgress, ActionError> {
    let kind = DecisionKind::ChooseMode {
        min: modes.min,
        max: modes.max,
        options: modes
            .options
            .iter()
            .map(|mode| mode.label.clone())
            .collect(),
    };
    Ok(ask(
        state,
        player_id,
        request,
        CastChoice::Modes,
        kind,
        MODE_PROMPT.into(),
    ))
}

fn ask_optional_costs(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    rules: &CastingRules,
    indexes: Vec<u32>,
) -> Result<CastProgress, ActionError> {
    let options: Vec<String> = indexes
        .iter()
        .filter_map(|index| rules.additional_costs.get(*index as usize))
        .map(|cost| match &cost.mana {
            Some(mana) => format!("{} {mana}", cost.label),
            None => cost.label.clone(),
        })
        .collect();
    let kind = DecisionKind::ChooseMode {
        min: 0,
        max: u32::try_from(options.len()).unwrap_or(u32::MAX),
        options,
    };
    Ok(ask(
        state,
        player_id,
        request,
        CastChoice::OptionalCosts { indexes },
        kind,
        OPTIONAL_COST_PROMPT.into(),
    ))
}

fn ask_cost_objects(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    count: u32,
) -> Result<CastProgress, ActionError> {
    let legal = state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .graveyard
                .iter()
                .filter(|card| **card != request.object_id)
                .copied()
                .map(SpellTarget::Object)
                .collect()
        })
        .unwrap_or_default();
    let kind = DecisionKind::ChooseObjects {
        min: count,
        max: count,
        legal,
        reveal_hidden: false,
        allow_repeats: false,
    };
    Ok(ask(
        state,
        player_id,
        request,
        CastChoice::CostObjects,
        kind,
        COST_OBJECTS_PROMPT.into(),
    ))
}

/// CR 601.2b: the caster announces X. The mana in the pool, shared among
/// the {X} symbols of `cost`, is the most that X can be.
fn ask_x(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    cost: &ManaCost,
) -> Result<CastProgress, ActionError> {
    let purpose = state.spell_purpose(request.object_id);
    let x_symbols = cost
        .symbols
        .iter()
        .filter(|symbol| **symbol == ManaSymbol::X)
        .count();
    let x_symbols = u32::try_from(x_symbols).unwrap_or(u32::MAX).max(1);
    let max = state
        .get_player(player_id)
        .map_or(0, |player| pool_total(&player.mana_pool, &purpose))
        / x_symbols;
    let kind = DecisionKind::ChooseNumber { min: 0, max };
    Ok(ask(
        state,
        player_id,
        request,
        CastChoice::X,
        kind,
        X_PROMPT.into(),
    ))
}

fn ask(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    choice: CastChoice,
    kind: DecisionKind,
    prompt: String,
) -> CastProgress {
    request.asked = true;
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.to_string(),
        kind,
        prompt,
        continuation: Continuation::after(AnswerContinuation::Extended(ExtendedAnswer::Cast {
            request: Box::new(request),
            choice,
        })),
    });
    CastProgress::AwaitsChoice
}

fn object_ids(targets: &[SpellTarget]) -> Vec<ObjectId> {
    targets
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}
