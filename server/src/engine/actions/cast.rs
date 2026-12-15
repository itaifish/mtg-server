use crate::game::card::{CardType, ObjectId};
use crate::game::effect::target_requirements;
use crate::game::event::GameEvent;
use crate::game::mana::{ManaCost, ManaRestriction, ManaSymbol, SymbolPayment};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::state::GameState;

use super::legality::{check_castable, check_targets, illegal, validate_player};
use super::{check_state_and_triggers, ActionError};

pub(crate) const UNEQUAL_X: &str = "every {X} in a cost takes the same amount of mana";

/// CR 601.2: puts the spell on the stack with its targets and pays its cost.
/// TODO: modes, additional costs, and alternative costs
pub fn cast_spell(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    mana_payment: &[SymbolPayment],
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    validate_player(state, player_id)?;
    let (card, mana_cost) = check_castable(state, player_id, object_id)?;
    let mana_cost = mana_cost.clone();
    let is_creature = card.definition.card_types.contains(&CardType::Creature);
    let is_colorless_eldrazi = card.definition.colors.is_empty()
        && card
            .definition
            .subtypes
            .iter()
            .any(|subtype| subtype == "Eldrazi");

    // CR 601.2c
    let requirements = card
        .definition
        .spell_effect
        .as_ref()
        .map(target_requirements)
        .unwrap_or_default();
    check_targets(state, player_id, &requirements, &targets)?;

    let x = x_value(&mana_cost, mana_payment)?;

    // CR 601.2h
    let player = state
        .get_player_mut(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?;
    player
        .mana_pool
        .try_pay_for(&mana_cost, mana_payment, &|restriction| {
            is_colorless_eldrazi && matches!(restriction, ManaRestriction::EldraziSpellOrAbility)
        })
        .map_err(|error| ActionError::Illegal(error.to_string()))?;

    // CR 601.2a
    state.push_to_stack(StackEntry::spell(object_id, player_id, targets, x));

    // CR 601.2i
    state.record_spell_cast(player_id, is_creature);
    state.emit_event(&GameEvent::SpellCast {
        object_id,
        controller: player_id.to_string(),
    });

    // CR 117.3c: the caster receives priority, and a new round of passes
    // starts.
    state.players_passed.clear();
    state.record_action();
    check_state_and_triggers(state);
    Ok(())
}

/// CR 107.3a: X is the amount of mana paid for an {X} in the cost. Zero for
/// a cost with no {X}.
fn x_value(cost: &ManaCost, payment: &[SymbolPayment]) -> Result<u32, ActionError> {
    let mut paid_for_x = cost
        .symbols
        .iter()
        .zip(payment)
        .filter(|(symbol, _)| **symbol == ManaSymbol::X)
        .map(|(_, payment)| payment.paid_with.len());
    let Some(x) = paid_for_x.next() else {
        return Ok(0);
    };
    if paid_for_x.any(|other| other != x) {
        return Err(illegal(UNEQUAL_X));
    }
    Ok(u32::try_from(x).unwrap_or(u32::MAX))
}
