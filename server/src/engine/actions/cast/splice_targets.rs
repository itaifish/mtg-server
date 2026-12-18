use std::ops::ControlFlow;

use crate::game::casting::{CastChoice, CastRequest};
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::{target_requirements, Effect};
use crate::game::state::{DecisionKind, GameState};

use super::super::legality::{illegal, next_repeatable_target_choices, ILLEGAL_TARGET};
use super::ask::ask;
use super::Step;

const SPLICE_TARGET_PROMPT: &str = "Choose a target for the spliced card";
const SPELL_TARGET_PROMPT: &str = "Choose a target for the spell";
const ONE_TARGET: u32 = 1;

/// CR 601.2b, 601.2c: splicing is announced before the targets are chosen,
/// so a spliced card that targets gets its targets after the splice choice.
/// The targets that came with the cast fill the requirements in order.
/// Each requirement left is asked for here, one at a time: the first
/// `spell_targets` of them belong to the spell, and the rest to the
/// spliced cards.
pub(super) fn ask_spliced_targets(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    spell_targets: usize,
    effect: Option<&Effect>,
    x: u32,
) -> Step<()> {
    let Some(effect) = effect else {
        return Ok(ControlFlow::Continue(()));
    };
    let mut requirements = target_requirements(effect);
    let chosen = request.targets.as_deref().unwrap_or_default();
    let given = chosen.len();
    if given >= requirements.len() {
        return Ok(ControlFlow::Continue(()));
    }
    for kinds in &mut requirements {
        bind_x_in_kinds(kinds, x);
    }
    let caster = (player_id, Some(request.object_id));
    // CR 601.2c, 115.1: a target is offered when it is legal with the
    // targets chosen before it and leaves a legal choice for each later one.
    let legal = next_repeatable_target_choices(state, caster, &requirements, chosen);
    if legal.is_empty() {
        return Err(illegal(ILLEGAL_TARGET));
    }
    let prompt = if given < spell_targets {
        SPELL_TARGET_PROMPT
    } else {
        SPLICE_TARGET_PROMPT
    };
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
        prompt.into(),
    );
    Ok(ControlFlow::Break(()))
}

#[cfg(test)]
#[path = "tests_splice_relation.rs"]
mod tests_splice_relation;
