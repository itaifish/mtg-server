use crate::game::card::ObjectId;
use crate::game::effect::blink::BlinkEffect;
use crate::game::event::{TriggerEvent, TriggerFilter, TriggerPlayerRef};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::GameState;

pub(crate) const REBOUND: &str =
    "Rebound: you may cast this card from exile without paying its mana cost.";

/// CR 702.88a: "at the beginning of your next upkeep, you may cast this
/// card from exile without paying its mana cost." CR 603.7: it is a
/// delayed triggered ability of the player who cast the spell.
pub(super) fn schedule(state: &mut GameState, card_id: ObjectId, controller: &str) {
    if !state.exile.contains(&card_id) {
        return;
    }
    let Some(card) = state.object_epoch(card_id) else {
        return;
    };
    state.continuous_effects.add_delayed_trigger(
        card_id,
        controller,
        TriggerEvent::PhaseStarted {
            phase: Phase::Beginning(BeginningStep::Upkeep),
        },
        vec![TriggerFilter::PlayerIs(TriggerPlayerRef::You)],
        BlinkEffect::ReboundCast { card }.into(),
        REBOUND,
    );
}
