use crate::engine::actions::ActionError;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::eldrazi::EldraziEffect;
use crate::game::keyword::Keyword;
use crate::game::state::{GameState, ResolutionContext};

use super::super::refs::{eval_value, referenced_objects};

const NO_TOUGHNESS: i32 = 0;

pub(super) fn resolve(
    state: &mut GameState,
    effect: &EldraziEffect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        EldraziEffect::HasteAndPowerByCount { target, count } => {
            let power = i32::try_from(eval_value(state, count, context)?).unwrap_or(i32::MAX);
            for object_id in referenced_objects(state, target, context)? {
                let affected = AffectedSelector::Object(object_id);
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::Ability,
                    Duration::UntilEndOfTurn,
                    affected.clone(),
                    Modification::AddKeyword(Keyword::Haste),
                ));
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::PowerToughnessC,
                    Duration::UntilEndOfTurn,
                    affected,
                    Modification::ModifyPT {
                        power,
                        toughness: NO_TOUGHNESS,
                    },
                ));
            }
        }
    }
    Ok(())
}
