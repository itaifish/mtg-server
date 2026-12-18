//! A cast that was stored when spectacle was a cost reduction replays to
//! the game it recorded.

use serde_json::Value as Json;

use super::tests_affinity_support::paid;
use super::tests_support::{
    add_mana, attack_bob, definition, game, in_hand, in_library, permanent, player, resolve, ALICE,
    BOB,
};
use crate::engine::actions::combat::declare_blockers;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{CastRequest, CastWay, CastingRules, SpectacleRule};
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::Value;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::Phase;
use crate::game::state::GameState;
use crate::store::action::GameAction;

const SKEWER: &str = "Skewer the Critics";
const LIFE_LOST: u32 = 1;
const ONE_RED: u32 = 1;
const THREE_RED: u32 = 3;
const SPECTACLE_SAVING: u32 = 2;
const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const LAND: &str = "Plains";
const REQUEST_FIELD: &str = "request";
const SPECTACLE_FIELD: &str = "spectacle";

/// Skewer the Critics as builds before the spectacle way defined it.
fn skewer_with_cost_reduction() -> CardDefinition {
    let skewer = definition(SKEWER);
    CardDefinition {
        casting: CastingRules {
            generic_reduction: Some(Value::Extended(ExtendedValue::Times {
                factor: SPECTACLE_SAVING,
                value: Box::new(Value::Extended(ExtendedValue::OpponentsWhoLostLifeThisTurn)),
            })),
            ..Default::default()
        },
        ..skewer
    }
}

/// Bob lost life this turn, and the card is in Alice's hand.
fn game_with(skewer: CardDefinition) -> (GameState, ObjectId) {
    let mut state = game();
    let id = in_hand(&mut state, ALICE, SKEWER);
    state.objects.get_mut(&id).unwrap().definition = skewer;
    state.lose_life(BOB, LIFE_LOST);
    (state, id)
}

/// Alice's Ragavan deals combat damage to Bob and exiles the card from the
/// top of his library, so Alice may cast it this turn.
fn game_after_ragavan_exiles(skewer: CardDefinition) -> (GameState, ObjectId) {
    let mut state = game();
    let id = in_library(&mut state, BOB, &[LAND, SKEWER])[1];
    state.objects.get_mut(&id).unwrap().definition = skewer;
    let ragavan = permanent(&mut state, ALICE, RAGAVAN);
    attack_bob(&mut state, &[ragavan]);
    resolve(&mut state);
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    while state.phase != Phase::PostcombatMain {
        resolve(&mut state);
    }
    assert!(state.may_cast_from_exile(ALICE, id));
    (state, id)
}

fn cast_at_bob(skewer: ObjectId, request: CastRequest) -> GameAction {
    GameAction::CastSpell {
        request: Box::new(CastRequest {
            object_id: skewer,
            targets: Some(vec![player(BOB)]),
            ..request
        }),
        hold_priority: true,
    }
}

/// The action as a build before the spectacle way stored it.
fn as_stored(action: &GameAction) -> GameAction {
    let mut json = serde_json::to_value(action).unwrap();
    let removed = json[REQUEST_FIELD]
        .as_object_mut()
        .unwrap()
        .remove(SPECTACLE_FIELD);
    assert!(removed.is_some());
    serde_json::from_value(json).unwrap()
}

/// The game as JSON, with the card's definition left out.
fn recorded(state: &GameState, skewer: ObjectId) -> Json {
    let mut state = state.clone();
    state.objects.get_mut(&skewer).unwrap().definition = CardDefinition::default();
    serde_json::to_value(&state).unwrap()
}

#[test]
fn a_new_cast_is_stored_with_spectacle_as_an_alternative_cost() {
    let action = cast_at_bob(0, CastRequest::default());

    let json = serde_json::to_value(&action).unwrap();

    assert_eq!(json[REQUEST_FIELD][SPECTACLE_FIELD], "AlternativeCost");
}

#[test]
fn a_stored_cast_without_the_field_reads_spectacle_as_a_cost_reduction() {
    let GameAction::CastSpell { request, .. } = as_stored(&cast_at_bob(0, CastRequest::default()))
    else {
        panic!("a cast action");
    };

    assert_eq!(request.spectacle, SpectacleRule::CostReduction);
}

#[test]
fn a_stored_cast_from_the_pool_replays_to_the_recorded_game() {
    let (mut recorded_game, old_card) = game_with(skewer_with_cost_reduction());
    let (mut replayed, new_card) = game_with(definition(SKEWER));
    assert_eq!(old_card, new_card);
    let action = cast_at_bob(old_card, CastRequest::default());
    for state in [&mut recorded_game, &mut replayed] {
        add_mana(state, ALICE, ManaType::Red, ONE_RED);
    }

    action.apply(&mut recorded_game, ALICE).unwrap();
    as_stored(&action).apply(&mut replayed, ALICE).unwrap();

    assert!(replayed.pending_decision.is_none());
    assert_eq!(replayed.cast_record(new_card).unwrap().way, CastWay::Normal);
    assert_eq!(
        recorded(&replayed, new_card),
        recorded(&recorded_game, old_card)
    );
}

// CR 601.2f: the reduction leaves {0} in place of {2}, so the stored
// payment has one entry for it.
#[test]
fn a_stored_cast_with_a_payment_for_each_symbol_replays_to_the_recorded_game() {
    let (mut recorded_game, old_card) = game_with(skewer_with_cost_reduction());
    let (mut replayed, new_card) = game_with(definition(SKEWER));
    let request = CastRequest {
        payment: Some(vec![paid(ManaType::Red, 0), paid(ManaType::Red, ONE_RED)]),
        ..Default::default()
    };
    let action = cast_at_bob(old_card, request);
    for state in [&mut recorded_game, &mut replayed] {
        add_mana(state, ALICE, ManaType::Red, ONE_RED);
    }

    action.apply(&mut recorded_game, ALICE).unwrap();
    as_stored(&action).apply(&mut replayed, ALICE).unwrap();

    assert_eq!(
        recorded(&replayed, new_card),
        recorded(&recorded_game, old_card)
    );
}

#[test]
fn a_stored_cast_before_an_opponent_lost_life_pays_the_mana_cost() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    add_mana(&mut state, ALICE, ManaType::Red, THREE_RED);
    let action = as_stored(&cast_at_bob(skewer, CastRequest::default()));

    action.apply(&mut state, ALICE).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), 0);
}

// CR 601.3: an effect lets the player cast the card from exile.
#[test]
fn a_stored_cast_from_exile_replays_to_the_recorded_game() {
    let (mut recorded_game, old_card) = game_after_ragavan_exiles(skewer_with_cost_reduction());
    let (mut replayed, new_card) = game_after_ragavan_exiles(definition(SKEWER));
    assert_eq!(old_card, new_card);
    let action = cast_at_bob(old_card, CastRequest::default());
    for state in [&mut recorded_game, &mut replayed] {
        add_mana(state, ALICE, ManaType::Red, ONE_RED);
    }

    action.apply(&mut recorded_game, ALICE).unwrap();
    as_stored(&action).apply(&mut replayed, ALICE).unwrap();

    assert!(replayed.pending_decision.is_none());
    assert!(replayed.stack.contains(&new_card));
    assert_eq!(replayed.cast_record(new_card).unwrap().way, CastWay::Normal);
    assert_eq!(
        recorded(&replayed, new_card),
        recorded(&recorded_game, old_card)
    );
}

// CR 601.2f: the stored payment has one entry for the {0} that the
// reduction leaves in place of {2}.
#[test]
fn a_stored_cast_from_exile_with_a_payment_for_each_symbol_replays_to_the_recorded_game() {
    let (mut recorded_game, old_card) = game_after_ragavan_exiles(skewer_with_cost_reduction());
    let (mut replayed, new_card) = game_after_ragavan_exiles(definition(SKEWER));
    let request = CastRequest {
        payment: Some(vec![paid(ManaType::Red, 0), paid(ManaType::Red, ONE_RED)]),
        ..Default::default()
    };
    let action = cast_at_bob(old_card, request);
    for state in [&mut recorded_game, &mut replayed] {
        add_mana(state, ALICE, ManaType::Red, ONE_RED);
    }

    action.apply(&mut recorded_game, ALICE).unwrap();
    as_stored(&action).apply(&mut replayed, ALICE).unwrap();

    assert!(replayed.stack.contains(&new_card));
    assert_eq!(
        recorded(&replayed, new_card),
        recorded(&recorded_game, old_card)
    );
}
