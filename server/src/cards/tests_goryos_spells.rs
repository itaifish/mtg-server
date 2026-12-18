use super::tests_control_support::choose_objects;
use super::tests_goryos_support::{settle_choosing, BEARS, SOLITUDE};
use super::tests_support::{
    add_mana, cast, game, graveyard, in_hand, life, object, permanent, player, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const STARTING_LIFE: i32 = 20;
const FORCE: &str = "Force of Negation";
const PITCH: CastWay = CastWay::Alternative(0);
const EVOKE: CastWay = CastWay::Alternative(0);
const BOB_INDEX: usize = 1;
const ALICE_INDEX: usize = 0;
const BEARS_MANA: u32 = 2;
const THOUGHTSEIZE_MANA: u32 = 1;
const BEARS_POWER: i32 = 2;

/// Bob casts `name` on his turn with enough mana, and Alice gets priority.
fn bob_casts(
    state: &mut GameState,
    name: &str,
    mana: (ManaType, u32),
    targets: Vec<SpellTarget>,
) -> ObjectId {
    let spell = in_hand(state, BOB, name);
    state.active_player_index = BOB_INDEX;
    state.priority_index = BOB_INDEX;
    add_mana(state, BOB, mana.0, mana.1);
    cast(state, BOB, spell, targets).unwrap();
    state.priority_index = ALICE_INDEX;
    spell
}

fn pitch_force(
    state: &mut GameState,
    target: ObjectId,
    pitched: ObjectId,
) -> Result<(), ActionError> {
    let force = in_hand(state, ALICE, FORCE);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: force,
            targets: Some(vec![object(target)]),
            way: Some(PITCH),
            cost_objects: Some(vec![pitched]),
            ..Default::default()
        },
    )
}

/// A blue and black card is a blue card.
#[test]
fn force_of_negation_pitches_a_psychic_frog_on_an_opponents_turn() {
    let mut state = game();
    let thoughtseize = bob_casts(
        &mut state,
        "Thoughtseize",
        (ManaType::Black, THOUGHTSEIZE_MANA),
        vec![player(ALICE)],
    );
    let frog = in_hand(&mut state, ALICE, "Psychic Frog");

    pitch_force(&mut state, thoughtseize, frog).unwrap();
    settle_choosing(&mut state, None);

    assert!(state.exile.contains(&frog));
    assert!(state.exile.contains(&thoughtseize));
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

#[test]
fn force_of_negation_cannot_pitch_a_card_that_is_not_blue() {
    let mut state = game();
    let thoughtseize = bob_casts(
        &mut state,
        "Thoughtseize",
        (ManaType::Black, THOUGHTSEIZE_MANA),
        vec![player(ALICE)],
    );
    let solitude = in_hand(&mut state, ALICE, SOLITUDE);

    assert!(pitch_force(&mut state, thoughtseize, solitude).is_err());
}

#[test]
fn force_of_negation_cannot_target_a_creature_spell() {
    let mut state = game();
    let bears = bob_casts(&mut state, BEARS, (ManaType::Green, BEARS_MANA), vec![]);
    let frog = in_hand(&mut state, ALICE, "Psychic Frog");

    assert!(pitch_force(&mut state, bears, frog).is_err());
}

/// A white and blue card is a white card, so Teferi pays for the evoke.
#[test]
fn solitude_is_evoked_by_exiling_teferi() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    let solitude = in_hand(&mut state, ALICE, SOLITUDE);
    let teferi = in_hand(&mut state, ALICE, "Teferi, Time Raveler");

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: solitude,
            targets: Some(vec![]),
            way: Some(EVOKE),
            ..Default::default()
        },
    )
    .unwrap();
    choose_objects(&mut state, ALICE, &[teferi]);
    settle_choosing(&mut state, Some(bears));

    assert!(state.exile.contains(&teferi));
    assert!(state.exile.contains(&bears));
    assert_eq!(graveyard(&state, ALICE), vec![solitude]);
    assert_eq!(life(&state, BOB), STARTING_LIFE + BEARS_POWER);
}
