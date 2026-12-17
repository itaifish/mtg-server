use std::ops::ControlFlow;

use crate::game::casting::{CastChoice, CastRequest};
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::{target_requirements, Effect};
use crate::game::state::{DecisionKind, GameState};

use super::super::legality::{illegal, legal_targets, ILLEGAL_TARGET};
use super::ask::ask;
use super::Step;

const SPLICE_TARGET_PROMPT: &str = "Choose a target for the spliced card";
const ONE_TARGET: u32 = 1;

/// CR 601.2b, 601.2c: splicing is announced before the targets are chosen,
/// so a spliced card that targets gets its targets after the splice choice.
/// The targets that came with the cast belong to the spell, and each
/// target the spliced cards add is asked for here, one at a time.
pub(super) fn ask_spliced_targets(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    effect: Option<&Effect>,
    x: u32,
) -> Step<()> {
    let Some(effect) = effect else {
        return Ok(ControlFlow::Continue(()));
    };
    let requirements = target_requirements(effect);
    let given = request.targets.as_ref().map_or(0, Vec::len);
    let Some(kinds) = requirements.get(given) else {
        return Ok(ControlFlow::Continue(()));
    };
    let mut kinds = kinds.clone();
    bind_x_in_kinds(&mut kinds, x);
    let legal = legal_targets(state, player_id, &kinds);
    if legal.is_empty() {
        return Err(illegal(ILLEGAL_TARGET));
    }
    let kind = DecisionKind::ChooseObjects {
        min: ONE_TARGET,
        max: ONE_TARGET,
        legal,
        reveal_hidden: false,
        allow_repeats: false,
    };
    ask(
        state,
        player_id,
        request.clone(),
        CastChoice::SpliceTargets,
        kind,
        SPLICE_TARGET_PROMPT.into(),
    );
    Ok(ControlFlow::Break(()))
}
