use super::tests_belcher_support::{payments, BLOOM, ISLAND, TAMESHI};
use super::tests_support::{add_mana, game, in_graveyard, in_hand, object, permanent, ALICE, BOB};
use crate::engine::actions::{activate_ability, cast_spell_with, play_land};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const REANIMATE: usize = 0;
const FIRST_LAND: &str = "Jwari Disruption";
const COMMAND: &str = "Kozilek's Command";
const COMMAND_MODES: [u32; 2] = [0, 2];
const COMMAND_X: u32 = 2;
const COMMAND_MANA: u32 = 4;
const RETURN_LAND_PROMPT: &str = "Choose a land you control to return to its owner's hand";
const ONE_TARGET_PROMPT: &str = "Choose a target";

fn prompt(state: &GameState) -> &str {
    &state.pending_decision.as_ref().expect("a decision").prompt
}

#[test]
fn a_return_land_cost_names_the_land_to_choose() {
    let mut state = game();
    let tameshi = permanent(&mut state, ALICE, TAMESHI);
    let land = in_hand(&mut state, ALICE, FIRST_LAND);
    play_land(&mut state, ALICE, land).unwrap();
    permanent(&mut state, ALICE, ISLAND);
    let bloom = in_graveyard(&mut state, ALICE, BLOOM);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    activate_ability(
        &mut state,
        ALICE,
        tameshi,
        REANIMATE,
        vec![object(bloom)],
        &payments(&[(ManaType::Blue, 0), (ManaType::White, 1)]),
    )
    .unwrap();

    assert_eq!(prompt(&state), RETURN_LAND_PROMPT);
}

#[test]
fn a_mode_with_one_target_asks_for_a_target() {
    let mut state = game();
    let command = in_hand(&mut state, ALICE, COMMAND);
    permanent(&mut state, BOB, ISLAND);
    add_mana(&mut state, ALICE, ManaType::Colorless, COMMAND_MANA);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(COMMAND_MODES.to_vec()),
            x: Some(COMMAND_X),
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(prompt(&state), ONE_TARGET_PROMPT);
}
