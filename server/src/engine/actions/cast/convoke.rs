use std::ops::ControlFlow;

use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::state::GameState;

use super::super::legality::illegal;
use super::ask::ask_convoke;
use super::cost::generic_mana;
use super::payment::{ColoredOff, COLOR_ORDER};
use super::{Step, INVALID_CONVOKE};

/// CR 702.51a: the creatures tapped for convoke and the mana they pay for.
#[derive(Default)]
pub(super) struct Convoked {
    pub(super) creatures: Vec<ObjectId>,
    pub(super) generic: u32,
    pub(super) colored: ColoredOff,
}

/// CR 702.51a, 702.51b: the creatures the caster taps to pay for mana of
/// `total`, the total cost with X as generic mana. `None` for a spell
/// with no convoke.
pub(super) fn choose_convoke(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    total: Option<&ManaCost>,
    x: u32,
) -> Step<Convoked> {
    let Some(total) = total else {
        return Ok(ControlFlow::Continue(Convoked::default()));
    };
    let generic = generic_mana(total, 0);
    let colored = colored_symbols(total);
    let candidates: Vec<ObjectId> = convoke_creatures(state, player_id)
        .into_iter()
        .filter(|(_, colors)| generic > 0 || colors.iter().any(|color| colored.contains(color)))
        .map(|(creature, _)| creature)
        .collect();
    let capacity = generic.saturating_add(u32::try_from(colored.len()).unwrap_or(u32::MAX));
    let most = capacity.min(u32::try_from(candidates.len()).unwrap_or(u32::MAX));
    Ok(match &request.convoke {
        Some(chosen) => {
            let convoked =
                assign(state, player_id, total, chosen).ok_or_else(|| illegal(INVALID_CONVOKE))?;
            ControlFlow::Continue(convoked)
        }
        None if most == 0 => ControlFlow::Continue(Convoked::default()),
        None => {
            // CR 601.2b: X was announced before the total cost was known.
            let request = CastRequest {
                x: Some(x),
                ..request.clone()
            };
            ask_convoke(state, player_id, request, &candidates, most);
            ControlFlow::Break(())
        }
    })
}

/// CR 702.51a: the untapped creatures the player controls, with the colors
/// of each. Summoning sickness does not matter, since convoke has no {T}.
pub(super) fn convoke_creatures(state: &GameState, player_id: &str) -> Vec<(ObjectId, Vec<Color>)> {
    state
        .effective_permanents()
        .into_iter()
        .filter(|(object_id, effective)| {
            effective.is_creature()
                && state
                    .objects
                    .get(object_id)
                    .is_some_and(|card| card.controller() == player_id && !card.tapped)
        })
        .map(|(object_id, effective)| (object_id, effective.colors))
        .collect()
}

fn colored_symbols(cost: &ManaCost) -> Vec<Color> {
    cost.symbols
        .iter()
        .filter_map(|symbol| match symbol {
            ManaSymbol::Colored(color) => Some(*color),
            _ => None,
        })
        .collect()
}

/// CR 702.51a: each creature pays for one colored mana of one of its
/// colors, or for one generic mana. A creature with fewer colors is placed
/// first, and a colored symbol is taken before generic mana. `None` when a
/// chosen creature can pay for nothing, or is not an untapped creature the
/// player controls.
fn assign(
    state: &GameState,
    player_id: &str,
    total: &ManaCost,
    chosen: &[ObjectId],
) -> Option<Convoked> {
    let available = convoke_creatures(state, player_id);
    let mut creatures: Vec<&(ObjectId, Vec<Color>)> = chosen
        .iter()
        .enumerate()
        .map(|(position, creature)| {
            let repeated = chosen[..position].contains(creature);
            available
                .iter()
                .find(|(candidate, _)| candidate == creature && !repeated)
        })
        .collect::<Option<_>>()?;
    creatures.sort_by_key(|(_, colors)| colors.len());
    let mut generic = generic_mana(total, 0);
    let mut colored = colored_symbols(total);
    let mut convoked = Convoked {
        creatures: chosen.to_vec(),
        ..Default::default()
    };
    for (_, colors) in creatures {
        let symbol = colored.iter().position(|color| colors.contains(color));
        if let Some(position) = symbol {
            let color = colored.remove(position);
            let index = COLOR_ORDER.iter().position(|listed| *listed == color)?;
            convoked.colored[index] += 1;
        } else if generic > 0 {
            generic -= 1;
            convoked.generic += 1;
        } else {
            return None;
        }
    }
    Some(convoked)
}
