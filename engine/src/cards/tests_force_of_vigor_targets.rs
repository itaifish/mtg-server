use super::tests_support::{game, graveyard, in_hand, object, permanent, resolve, ALICE, BOB};
use crate::engine::actions::legality::VARIABLE_TARGET_COUNT;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const FORCE: &str = "Force of Vigor";
const PITCHED: &str = "Arboreal Grazer";
const ARTIFACT: &str = "Amulet of Vigor";
const ENCHANTMENT: &str = "Spelunking";
const BOB_SEAT: usize = 1;
const PITCH_COST: usize = 0;
/// CR 601.2c: "up to two target artifacts and/or enchantments".
const FEWEST: usize = 0;

struct Board {
    state: GameState,
    force: ObjectId,
    pitched: ObjectId,
    artifact: ObjectId,
    enchantment: ObjectId,
}

/// Alice controls an artifact and an enchantment, and Bob holds Force of
/// Vigor and a green card to exile for it on Alice's turn.
fn board() -> Board {
    let mut state = game();
    let artifact = permanent(&mut state, ALICE, ARTIFACT);
    let enchantment = permanent(&mut state, ALICE, ENCHANTMENT);
    let force = in_hand(&mut state, BOB, FORCE);
    let pitched = in_hand(&mut state, BOB, PITCHED);
    state.priority_index = BOB_SEAT;
    Board {
        state,
        force,
        pitched,
        artifact,
        enchantment,
    }
}

fn cast_force(board: &mut Board, targets: Vec<SpellTarget>) -> Result<(), ActionError> {
    cast_spell_with(
        &mut board.state,
        BOB,
        CastRequest {
            object_id: board.force,
            targets: Some(targets),
            way: Some(CastWay::Alternative(PITCH_COST)),
            cost_objects: Some(vec![board.pitched]),
            ..Default::default()
        },
    )
}

#[test]
fn force_of_vigor_lists_none_as_its_fewest_targets() {
    let board = board();

    let fewest = for_player(&board.state, BOB)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                fewest_targets,
                ..
            } if object_id == board.force => Some(fewest_targets),
            _ => None,
        });

    assert_eq!(fewest, Some(Some(FEWEST)));
}

#[test]
fn force_of_vigor_is_cast_with_no_target() {
    let mut board = board();

    cast_force(&mut board, vec![]).unwrap();
    resolve(&mut board.state);

    assert!(board.state.battlefield.contains(&board.artifact));
    assert!(board.state.battlefield.contains(&board.enchantment));
    assert!(graveyard(&board.state, BOB).contains(&board.force));
}

#[test]
fn force_of_vigor_destroys_its_one_target() {
    let mut board = board();
    let target = object(board.enchantment);

    cast_force(&mut board, vec![target]).unwrap();
    resolve(&mut board.state);

    assert!(graveyard(&board.state, ALICE).contains(&board.enchantment));
    assert!(board.state.battlefield.contains(&board.artifact));
}

#[test]
fn force_of_vigor_destroys_both_targets() {
    let mut board = board();
    let targets = vec![object(board.artifact), object(board.enchantment)];

    cast_force(&mut board, targets).unwrap();
    resolve(&mut board.state);

    assert!(graveyard(&board.state, ALICE).contains(&board.artifact));
    assert!(graveyard(&board.state, ALICE).contains(&board.enchantment));
}

// CR 115.3
#[test]
fn force_of_vigor_refuses_one_artifact_twice() {
    let mut board = board();
    let artifact = object(board.artifact);

    assert_illegal(
        cast_force(&mut board, vec![artifact.clone(), artifact]),
        VARIABLE_TARGET_COUNT,
    );
}
