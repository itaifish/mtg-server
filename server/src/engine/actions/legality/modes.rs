use crate::game::casting::{Mode, ModeEffect, Modes};
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::target_requirements;
use crate::game::state::GameState;

use super::{illegal, legal_targets};
use crate::engine::actions::ActionError;

/// Before X is announced, a target restricted by X is checked with the
/// largest X, so the mode is offered when some X makes it legal.
pub(crate) const UNANNOUNCED_X: u32 = u32::MAX;
pub(crate) const TOO_FEW_MODES: &str = "too few modes of this spell have a legal target";

/// CR 700.2a: the indexes of the modes the caster can choose. A mode that
/// needs a target with no legal choice cannot be chosen.
pub(crate) fn choosable_modes(
    state: &GameState,
    player_id: &str,
    modes: &Modes,
    x: u32,
) -> Vec<u32> {
    (0..)
        .zip(&modes.options)
        .filter(|(_, mode)| mode_can_be_chosen(state, player_id, mode, x))
        .map(|(index, _)| index)
        .collect()
}

/// CR 700.2a: a spell with fewer choosable modes than it needs cannot be
/// cast.
pub(crate) fn check_enough_modes(
    state: &GameState,
    player_id: &str,
    modes: &Modes,
) -> Result<(), ActionError> {
    let choosable = choosable_modes(state, player_id, modes, UNANNOUNCED_X).len();
    if u32::try_from(choosable).unwrap_or(u32::MAX) < modes.min {
        return Err(illegal(TOO_FEW_MODES));
    }
    Ok(())
}

/// CR 115.1b: a mode with "any number of" or "up to N" targets can be
/// chosen with zero targets.
fn mode_can_be_chosen(state: &GameState, player_id: &str, mode: &Mode, x: u32) -> bool {
    let ModeEffect::Fixed(effect) = &mode.effect else {
        return true;
    };
    target_requirements(effect).into_iter().all(|mut kinds| {
        bind_x_in_kinds(&mut kinds, x);
        !legal_targets(state, player_id, &kinds).is_empty()
    })
}
