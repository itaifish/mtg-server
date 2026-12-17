use crate::game::card::ObjectId;
use crate::game::effect::extended::{ExtendedEffect, ObjectRef};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::Effect;
use crate::game::state::GameState;

/// CR 400.7: "untap it" names the permanent the event was about, as it was
/// when the ability triggered.
pub(super) fn bind_untap_epoch(state: &GameState, effect: &mut Effect) {
    let Effect::Extended(extended) = effect else {
        return;
    };
    let ExtendedEffect::Ramp(RampEffect::UntapObject {
        object: ObjectRef::Bound(object_id),
    }) = extended.as_ref()
    else {
        return;
    };
    if let Some(object) = state.object_epoch(*object_id) {
        **extended = ExtendedEffect::Ramp(RampEffect::UntapPermanent { object });
    }
}

/// CR 400.7: "return it" names the card the source became when it was put
/// into the graveyard.
pub(super) fn bind_source_epoch(state: &GameState, source_id: ObjectId, effect: &mut Effect) {
    let Effect::Extended(extended) = effect else {
        return;
    };
    let ExtendedEffect::Toolbox(ToolboxEffect::ReturnSourceFromGraveyard { epoch, .. }) =
        extended.as_mut()
    else {
        return;
    };
    *epoch = state
        .objects
        .get(&source_id)
        .map(|source| source.zone_timestamp);
}
