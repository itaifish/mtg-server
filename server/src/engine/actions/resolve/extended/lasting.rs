use crate::engine::actions::ActionError;
use crate::game::card::CardType;
use crate::game::continuous::{
    AffectedSelector, ContinuousEffect, Duration, Layer, Modification, RuleEffectKind,
};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::state::{GameState, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::refs::referenced_objects;
use super::{add_continuous, unhandled};

/// Continuous effects and delayed triggers that outlast the resolution.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::Continuous {
            target,
            layer,
            modification,
            duration,
        } => {
            let objects = referenced_objects(state, target, context)?;
            add_continuous(
                state,
                context,
                objects,
                *layer,
                modification.clone(),
                duration.clone(),
            );
        }
        ExtendedEffect::DelayedTrigger {
            trigger,
            filters,
            effect,
            description,
        } => {
            state.continuous_effects.add_delayed_trigger(
                context.source_id,
                context.controller.clone(),
                trigger.clone(),
                filters.clone(),
                effect.clone(),
                description.clone(),
            );
        }
        ExtendedEffect::MayCastFromGraveyard { target } => {
            for object_id in referenced_objects(state, target, context)? {
                let in_graveyard =
                    matches!(state.find_zone(object_id), Some((ZoneType::Graveyard, _)));
                let Some(object) = state.object_epoch(object_id).filter(|_| in_graveyard) else {
                    continue;
                };
                state.add_rule_effect(
                    RuleEffectKind::MayCastFromGraveyard {
                        object,
                        player: context.controller.clone(),
                    },
                    Duration::UntilEndOfTurn,
                );
            }
        }
        ExtendedEffect::AnimateArtifact { target } => {
            for object_id in referenced_objects(state, target, context)? {
                let duration = Duration::UntilNextTurn(context.controller.clone());
                let affected = AffectedSelector::Objects(vec![object_id]);
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::Type,
                    duration.clone(),
                    affected.clone(),
                    Modification::AddTypes {
                        card_types: vec![CardType::Creature],
                        subtypes: vec![],
                        supertypes: vec![],
                    },
                ));
                state.add_continuous_effect(ContinuousEffect::new(
                    context.source_id,
                    Layer::PowerToughnessB,
                    duration,
                    affected,
                    Modification::SetPTToManaValue,
                ));
            }
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}
