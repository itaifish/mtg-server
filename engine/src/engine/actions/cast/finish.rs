use std::ops::ControlFlow;

use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{effect_as_cast, CastRequest, CastWay};
use crate::game::continuous::CastRecord;
use crate::game::effect::extended::{target_requirements_as_cast, ExtendedEffect};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::{target_requirements, Effect};
use crate::game::event::{object_matches_filters, GameEvent, PendingTrigger};
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::GameState;

use crate::engine::actions::legality::{
    check_target_count, check_targets_from, fewest_effect_targets, illegal,
};
use crate::engine::actions::ActionError;

use super::cost::reduce_generic;
use super::splice::with_spliced_effects;
use super::splice_targets::ask_spliced_targets;
use super::targets::mode_targets;
use super::{
    Step, CASCADE_TRIGGER, CASUALTY_TRIGGER, INVALID_CASUALTY, REPLICATE_TRIGGER, STORM_TRIGGER,
};

/// The choices of CR 601.2b that decide the effect of the spell.
pub(super) struct SpellShape<'a> {
    pub(super) modes: &'a [u32],
    pub(super) x: u32,
    pub(super) way: CastWay,
    /// CR 118.8b, 601.2c
    pub(super) optional_cost_chosen: bool,
    /// CR 702.47a
    pub(super) spliced: &'a [ObjectId],
}

/// CR 601.2c: the effect the spell is cast with and its targets.
pub(super) fn spell_effect_and_targets(
    state: &mut GameState,
    player_id: &str,
    request: &mut CastRequest,
    definition: &CardDefinition,
    shape: SpellShape,
) -> Step<(Option<Effect>, Vec<SpellTarget>)> {
    let SpellShape {
        modes: chosen_modes,
        x,
        way,
        optional_cost_chosen,
        spliced,
    } = shape;
    let Some(modes) = &definition.casting.modes else {
        let effect = effect_as_cast(definition.spell_effect.as_ref(), None, &[], &[], x);
        // CR 702.47b: spliced effects add their targets after the targets of
        // the spell, so a shorter list would give their targets to the spell.
        let fewest = effect
            .as_ref()
            .filter(|_| spliced.is_empty())
            .and_then(|effect| {
                let slots = target_requirements_as_cast(effect, optional_cost_chosen).len();
                fewest_effect_targets(effect, slots)
            });
        let spell_targets = effect
            .as_ref()
            .map_or(0, |effect| target_requirements(effect).len());
        let effect = with_spliced_effects(state, effect, spliced);
        if !spliced.is_empty() {
            let asked =
                ask_spliced_targets(state, player_id, request, spell_targets, effect.as_ref(), x)?;
            if asked.is_break() {
                return Ok(ControlFlow::Break(()));
            }
        }
        let targets = request.targets.clone().unwrap_or_default();
        let targets = if let CastWay::Alternative(index) = way {
            let bestowed = definition
                .casting
                .alternative_costs
                .get(index)
                .is_some_and(|cost| cost.kind == crate::game::casting::AlternativeCostKind::Bestow);
            if bestowed {
                check_targets_from(
                    state,
                    player_id,
                    Some(request.object_id),
                    &crate::game::casting::bestow_target_requirements(),
                    &targets,
                )?;
                return Ok(ControlFlow::Continue((effect, targets)));
            }
            targets
        } else {
            targets
        };
        let spell = CastSpell {
            caster: player_id,
            object_id: request.object_id,
            optional_cost_chosen,
        };
        return checked_targets(state, spell, effect, fewest, targets);
    };
    let Some(per_mode) = mode_targets(state, player_id, request, modes, chosen_modes, x)? else {
        return Ok(ControlFlow::Break(()));
    };
    let counts: Vec<usize> = per_mode.iter().map(Vec::len).collect();
    let effect = effect_as_cast(None, Some(modes), chosen_modes, &counts, x);
    let effect = with_spliced_effects(state, effect, spliced);
    let spell = CastSpell {
        caster: player_id,
        object_id: request.object_id,
        optional_cost_chosen,
    };
    checked_targets(state, spell, effect, None, per_mode.concat())
}

/// CR 601.2c: the spell whose targets are checked.
#[derive(Clone, Copy)]
pub(super) struct CastSpell<'a> {
    pub(super) caster: &'a str,
    pub(super) object_id: ObjectId,
    /// CR 118.8b, 601.2c
    pub(super) optional_cost_chosen: bool,
}

pub(super) fn checked_targets(
    state: &GameState,
    spell: CastSpell,
    effect: Option<Effect>,
    fewest: Option<usize>,
    targets: Vec<SpellTarget>,
) -> Step<(Option<Effect>, Vec<SpellTarget>)> {
    let requirements = effect
        .as_ref()
        .map(|effect| target_requirements_as_cast(effect, spell.optional_cost_chosen))
        .unwrap_or_default();
    check_target_count(
        state,
        spell.caster,
        Some(spell.object_id),
        &requirements,
        fewest,
        &targets,
    )?;
    Ok(ControlFlow::Continue((effect, targets)))
}

/// CR 601.2f: "This spell costs {N} less to cast if it targets ...".
/// Returns whether the cost was reduced.
pub(super) fn reduce_for_targets(
    state: &GameState,
    definition: &CardDefinition,
    base: &mut ManaCost,
    targets: &[SpellTarget],
) -> bool {
    let Some(reduction) = &definition.casting.target_reduction else {
        return false;
    };
    let applies = targets.iter().any(|target| match target {
        SpellTarget::Object(object_id) => {
            object_matches_filters(state, *object_id, &reduction.filters)
        }
        SpellTarget::Player(_) => false,
    });
    if applies {
        reduce_generic(base, reduction.amount);
    }
    applies
}

/// CR 202.3: the mana value of the spell, with the X it was cast with
/// (CR 202.3e) and the cost of the halves that are cast (CR 709.3b).
pub(super) fn spell_mana_value(definition: &CardDefinition, modes: &[u32], x: u32) -> u32 {
    let cost = definition
        .casting
        .mode_cost(modes)
        .or_else(|| definition.mana_cost.clone());
    cost.map_or(0, |cost| {
        let x_symbols = cost
            .symbols
            .iter()
            .filter(|symbol| **symbol == ManaSymbol::X)
            .count();
        let x_symbols = u32::try_from(x_symbols).unwrap_or(u32::MAX);
        cost.mana_value()
            .saturating_add(x.saturating_mul(x_symbols))
    })
}

/// What the card that was cast is, for the facts of the turn and the
/// abilities that trigger as it is cast.
pub(super) struct CastFacts {
    pub(super) is_creature: bool,
    pub(super) is_instant_or_sorcery: bool,
    /// CR 702.40a
    pub(super) has_storm: bool,
    /// CR 702.85c: each instance of cascade triggers separately.
    pub(super) cascades: u32,
}

/// CR 601.2i: the spell becomes cast. CR 117.3c: the caster receives
/// priority, and a new round of passes starts.
pub(super) fn finish_cast(
    state: &mut GameState,
    player_id: &str,
    entry: StackEntry,
    record: CastRecord,
    cast: CastFacts,
) {
    let object_id = entry.source_id();
    let targets = entry.targets.clone();
    let x = entry.x;
    let replicate_count = record.replicate_count;
    let casualty_power = record.casualty_power;
    state.push_to_stack(entry);
    // CR 601.2i: a permission to cast the card without paying its mana
    // cost is spent once the spell is cast. Without this, a card that
    // went back to exile would be cast over and over.
    state.revoke_free_cast(object_id);
    state.record_cast(object_id, record);
    // CR 702.40a: "copy it for each other spell that was cast before it
    // this turn", by any player.
    let spells_before = state.turn_trackers.spells_cast.values().sum::<u32>();
    state.record_spell_cast(player_id, cast.is_creature);
    let colors = state
        .effective_card(object_id)
        .map(|spell| spell.colors)
        .unwrap_or_default();
    state.turn_trackers.record_spell_colors(player_id, &colors);
    if cast.is_instant_or_sorcery {
        state
            .turn_trackers
            .record_instant_or_sorcery_cast(player_id);
    }
    state.emit_event(&GameEvent::SpellCast {
        object_id,
        controller: player_id.to_string(),
    });
    state.log_optional_costs_paid(object_id, player_id);
    state.announce_targets(object_id);
    if cast.has_storm {
        state.turn_trackers.record_storm_count(spells_before);
    }
    if cast.has_storm && spells_before > 0 {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: ExtendedEffect::CopySpell {
                spell: object_id,
                copies: spells_before,
                targets: targets.clone(),
                x,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: STORM_TRIGGER.into(),
        });
    }
    // CR 702.85a: the mana value is the spell's as it was cast.
    let cascade_mana_value = state.mana_value(object_id);
    for _ in 0..cast.cascades {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: LivingEndEffect::Cascade {
                mana_value: cascade_mana_value,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: CASCADE_TRIGGER.into(),
        });
    }
    // CR 702.56a: "When you cast this spell, if a replicate cost was paid
    // for it, copy it for each time its replicate cost was paid."
    if replicate_count > 0 {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: ExtendedEffect::CopySpell {
                spell: object_id,
                copies: replicate_count,
                targets: targets.clone(),
                x,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: REPLICATE_TRIGGER.into(),
        });
    }
    if let Some(power) = casualty_power {
        state.pending_triggers.push(PendingTrigger {
            source_id: object_id,
            controller: player_id.to_string(),
            effect: crate::game::effect::supplemental::SupplementalEffect::CasualtyCopy {
                spell: object_id,
                targets,
                x,
                power,
            }
            .into(),
            needs_targets: false,
            target_optional: false,
            description: CASUALTY_TRIGGER.into(),
        });
    }
    state.players_passed.clear();
}

/// CR 702.153a: the creature must be one the caster controls, and its
/// power is the X of the copy.
pub(super) fn check_casualty(
    state: &GameState,
    player_id: &str,
    creature: ObjectId,
) -> Result<u32, ActionError> {
    let on_battlefield = state.battlefield.contains(&creature);
    let controlled = state
        .objects
        .get(&creature)
        .is_some_and(|card| card.controller() == player_id);
    let effective = state.effective_card(creature);
    let is_creature = effective.as_ref().is_some_and(|card| card.is_creature());
    if !on_battlefield || !controlled || !is_creature {
        return Err(illegal(INVALID_CASUALTY));
    }
    let power = effective.and_then(|card| card.power).unwrap_or(0);
    Ok(u32::try_from(power.max(0)).unwrap_or(u32::MAX))
}

pub(super) fn object_ids(targets: &[SpellTarget]) -> Vec<ObjectId> {
    targets
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}
