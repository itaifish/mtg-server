use serde::Deserialize;
use serde_json::Value;

use crate::game::card::CardDefinition;
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{ControllerFilter, Selector, TargetSpec};

/// Whether the spell acts on each creature or permanent whoever controls
/// it, as Supreme Verdict and Wrath of the Skies do.
pub(crate) fn hits_every_side(definition: &CardDefinition) -> bool {
    definition
        .spell_effect
        .as_ref()
        .and_then(|effect| serde_json::to_value(effect).ok())
        .is_some_and(|effect| has_sweep(&effect))
}

/// The serialized effect is walked so that a sweep inside any other effect
/// is found.
fn has_sweep(node: &Value) -> bool {
    is_sweep(node)
        || match node {
            Value::Object(fields) => fields.values().any(has_sweep),
            Value::Array(items) => items.iter().any(has_sweep),
            _ => false,
        }
}

/// The node is read back as the types that sweep, so no serialized name is
/// spelled here and a renamed variant does not compile.
fn is_sweep(node: &Value) -> bool {
    let each_of_every_side = matches!(
        TargetSpec::deserialize(node),
        Ok(TargetSpec::Each(
            Selector::Creatures {
                controller: ControllerFilter::Any,
                ..
            } | Selector::Permanents {
                controller: ControllerFilter::Any,
                ..
            }
        ))
    );
    each_of_every_side
        || matches!(
            ExtendedEffect::deserialize(node),
            Ok(ExtendedEffect::DestroyEach { .. })
        )
}
