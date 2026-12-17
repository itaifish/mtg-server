use serde_json::json;

use crate::engine::actions::resolve_choice;
use crate::engine::actions::tests_support::{creature, main_phase_game, ALICE};
use crate::game::card::ObjectId;
use crate::game::effect::extended::ObjectEpoch;
use crate::game::effect::Effect;
use crate::game::event::TriggerEvent;
use crate::game::stack::StackEntryKind;
use crate::game::state::tests_helper::{add_object, add_watcher, triggers_from};
use crate::game::state::{
    Continuation, DecisionKind, GameState, PendingDecision, ResolutionCompletion, ResolutionContext,
};
use crate::game::zone::ZoneType;

const SIZE: i32 = 2;
const ONE_ENTRY: usize = 1;

/// The last two steps of a Living End return as a stored game holds them.
/// The last one resolves next.
fn stored_steps(card: ObjectEpoch) -> Vec<Effect> {
    serde_json::from_value(json!([
        { "Extended": { "LivingEnd": "FinishReturn" } },
        { "Extended": { "LivingEnd": { "ReturnTogether": { "card": card } } } },
    ]))
    .expect("the stored steps load")
}

fn exiled_creature(state: &mut GameState) -> ObjectEpoch {
    let card = add_object(state, ALICE, creature(SIZE, SIZE));
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(card);
    state.move_object(card, ZoneType::Exile);
    state.object_epoch(card).expect("the card is in exile")
}

fn triggers_of(state: &GameState, source: ObjectId) -> usize {
    let on_stack = state
        .stack
        .entries()
        .iter()
        .filter(|entry| {
            matches!(entry.kind, StackEntryKind::Ability { source_id, .. } if source_id == source)
        })
        .count();
    triggers_from(state, source) + on_stack
}

// CR 603.6a: a stored game that waited on a choice in the middle of a
// Living End return goes on. The card returns, and the group of permanents
// that enter together is finished, so the entry is seen.
#[test]
fn a_stored_living_end_return_goes_on_after_its_choice() {
    let mut state = main_phase_game();
    let watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        vec![],
    );
    let card = exiled_creature(&mut state);
    state.begin_simultaneous_entry();
    let context = ResolutionContext {
        controller: ALICE.into(),
        ..Default::default()
    };
    state.pending_decision = Some(PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::effects(
            context,
            stored_steps(card),
            ResolutionCompletion::Nothing,
        ),
    });

    resolve_choice(&mut state, ALICE, true).unwrap();

    assert!(state.battlefield.contains(&card.object_id));
    assert!(state.simultaneous_entry.is_none());
    assert_eq!(triggers_of(&state, watcher), ONE_ENTRY);
}
