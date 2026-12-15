use crate::game::card::ObjectId;
use crate::game::casting::{CastingRules, Modes};
use crate::game::mana::ManaCost;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::super::legality::illegal;
use super::super::ActionError;
use super::{FUSE_ONLY_FROM_HAND, INVALID_COST_OBJECTS, INVALID_MODES};

/// CR 709.3: the cost of a split card cast with the chosen modes.
pub(super) fn mode_cost(rules: &CastingRules, chosen: &[u32]) -> Option<ManaCost> {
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

/// CR 702.102a: both halves of a split card with fuse are cast together
/// only from the hand.
pub(in crate::engine::actions) fn check_fuse_zone(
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

/// CR 700.2: the count of modes is in range, each exists, and none is
/// chosen twice.
pub(super) fn check_modes(modes: &Modes, chosen: &[u32]) -> Result<(), ActionError> {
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
pub(super) fn check_cost_objects(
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
