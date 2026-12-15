use crate::game::card::{CardInstance, CardType};
use crate::game::effect::{Condition, ControllerFilter, Filter, Selector};
use crate::game::event::card_matches_filters;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::ActionError;

const FILTERED_PLAYERS: &str = "a player selector with filters";

/// The players and permanents that `selector` matches, where "you" is the
/// player `you`. Players come in turn order and permanents in object order.
pub(crate) fn select(
    state: &GameState,
    selector: &Selector,
    you: &str,
) -> Result<Vec<SpellTarget>, ActionError> {
    let (controller, filters, card_type) = match selector {
        Selector::Creatures {
            controller,
            filters,
        } => (controller, filters, Some(CardType::Creature)),
        Selector::Permanents {
            controller,
            filters,
        } => (controller, filters, None),
        Selector::Players { filters } => return select_players(state, filters),
    };

    Ok(state
        .battlefield
        .iter()
        .filter(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                is_controlled_by(card, controller, you)
                    && card_type.is_none_or(|t| card.definition.card_types.contains(&t))
                    && card_matches_filters(&card.definition, filters)
            })
        })
        .map(|object_id| SpellTarget::Object(*object_id))
        .collect())
}

fn select_players(state: &GameState, filters: &[Filter]) -> Result<Vec<SpellTarget>, ActionError> {
    // Every filter describes an object, so none can apply to a player.
    if !filters.is_empty() {
        return Err(ActionError::Unimplemented(FILTERED_PLAYERS.into()));
    }
    Ok(state
        .living_turn_order
        .iter()
        .cloned()
        .map(SpellTarget::Player)
        .collect())
}

fn is_controlled_by(card: &CardInstance, filter: &ControllerFilter, you: &str) -> bool {
    match filter {
        ControllerFilter::You => card.controller() == you,
        ControllerFilter::Opponent => card.controller() != you,
        ControllerFilter::Any => true,
    }
}

/// Whether `condition` is true for the player `you`.
pub(crate) fn condition_holds(
    state: &GameState,
    condition: &Condition,
    you: &str,
) -> Result<bool, ActionError> {
    let life_total = || {
        state
            .get_player(you)
            .map(|player| i64::from(player.life_total))
    };
    Ok(match condition {
        Condition::ControlPermanent(selector) => !select(state, selector, you)?.is_empty(),
        Condition::OpponentControlsPermanent(selector) => select(state, selector, you)?
            .iter()
            .any(|target| is_controlled_by_opponent(state, target, you)),
        Condition::LifeAtOrBelow(limit) => {
            life_total().is_some_and(|life| life <= i64::from(*limit))
        }
        Condition::LifeAtOrAbove(limit) => {
            life_total().is_some_and(|life| life >= i64::from(*limit))
        }
        Condition::ControlsAll(selectors) => selectors
            .iter()
            .all(|selector| select(state, selector, you).is_ok_and(|found| !found.is_empty())),
        // The ability's source is not part of this check. Mana abilities
        // evaluate it in `mana_produced`.
        Condition::SourceHasImprint => false,
        Condition::StackIsEmpty => state.stack.is_empty(),
    })
}

fn is_controlled_by_opponent(state: &GameState, target: &SpellTarget, you: &str) -> bool {
    match target {
        SpellTarget::Object(object_id) => state
            .objects
            .get(object_id)
            .is_some_and(|card| card.controller() != you),
        SpellTarget::Player(_) => false,
    }
}
