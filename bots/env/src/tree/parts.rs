//! The `card_parts.csv` row of the mode or activated ability a candidate
//! picks. The row comes from the part as the engine has it now:
//! 1. the effective activated abilities of the source in its zone
//!    (CR 613), including an ability an effect grants;
//! 2. the modes of the spell being cast;
//! 3. the modes of a choice an ability makes as it resolves or goes on the
//!    stack (CR 700.2), keyed as a mode with that one effect.
//!
//! A part the table does not hold reads as `PartId::UNKNOWN`.

use mtg_bots_contract::features::{part_key, PartKind};
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::parts::PartId;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::{CastChoice, Mode};
use mtg_engine::game::effect::extended::{ExtendedAnswer, ExtendedEffect};
use mtg_engine::game::effect::Effect;
use mtg_engine::game::state::{AnswerContinuation, GameState, PendingDecision};
use serde_json::{to_value, Result as JsonResult, Value};

use super::Ctx;

fn lookup(tables: &Tables, kind: PartKind, part: JsonResult<Value>) -> PartId {
    part.map_or(PartId::UNKNOWN, |value| {
        tables.parts.id(&part_key(kind, &value))
    })
}

/// Activated ability `index` of `object` in the zone it is in, as
/// `LegalAction::ActivateAbility` and the mana sources number them.
pub(crate) fn ability_part(ctx: &Ctx, object: ObjectId, index: usize) -> PartId {
    effective_ability_part(ctx.tables, ctx.state, object, index)
}

fn effective_ability_part(
    tables: &Tables,
    state: &GameState,
    object: ObjectId,
    index: usize,
) -> PartId {
    let Some((zone, _)) = state.find_zone(object) else {
        return PartId::UNKNOWN;
    };
    state
        .effective_card(object)
        .and_then(|card| card.activated_abilities(zone).get(index).cloned())
        .map_or(PartId::UNKNOWN, |ability| {
            lookup(tables, PartKind::Ability, to_value(&ability))
        })
}

/// Mode `index` of the spell `object` is being cast as.
pub(crate) fn mode_part(ctx: &Ctx, object: ObjectId, index: u32) -> PartId {
    spell_mode_part(ctx.tables, ctx.state, object, index)
}

fn spell_mode_part(tables: &Tables, state: &GameState, object: ObjectId, index: u32) -> PartId {
    state
        .objects
        .get(&object)
        .and_then(|card| card.definition.casting.modes.as_ref())
        .and_then(|modes| modes.options.get(usize::try_from(index).ok()?))
        .map_or(PartId::UNKNOWN, |mode| {
            lookup(tables, PartKind::Mode, to_value(mode))
        })
}

fn effect_part(tables: &Tables, label: &str, effect: &Effect) -> PartId {
    let mode = Mode::fixed(label.to_owned(), effect.clone());
    lookup(tables, PartKind::Mode, to_value(&mode))
}

/// The effect of mode `position` of a modal triggered ability.
fn trigger_mode_effect(effect: &Effect, position: usize) -> Option<&Effect> {
    let Effect::Extended(extended) = effect else {
        return None;
    };
    let ExtendedEffect::ChooseModes { modes, .. } = extended.as_ref() else {
        return None;
    };
    modes.get(position).map(|mode| &mode.effect)
}

/// Option `index` of `decision`, a choice the engine asked as modes.
/// `PartId::NONE` when the options are not modes the engine holds the
/// effects of, such as the order of triggers or a replacement effect.
pub(crate) fn option_part(
    tables: &Tables,
    state: &GameState,
    decision: &PendingDecision,
    label: &str,
    index: u32,
) -> PartId {
    let Ok(position) = usize::try_from(index) else {
        return PartId::UNKNOWN;
    };
    match &decision.continuation.answer {
        AnswerContinuation::ChooseOptions { options } => options
            .get(position)
            .map_or(PartId::UNKNOWN, |effect| effect_part(tables, label, effect)),
        AnswerContinuation::TriggerModes { trigger_index } => state
            .pending_triggers
            .get(*trigger_index)
            .and_then(|trigger| trigger_mode_effect(&trigger.effect, position))
            .map_or(PartId::UNKNOWN, |effect| effect_part(tables, label, effect)),
        AnswerContinuation::Extended(ExtendedAnswer::Cast {
            request,
            choice: CastChoice::OfferedModes { offered },
        }) => offered.get(position).map_or(PartId::UNKNOWN, |mode| {
            spell_mode_part(tables, state, request.object_id, *mode)
        }),
        _ => PartId::NONE,
    }
}

#[cfg(test)]
#[path = "parts_test.rs"]
mod tests;
