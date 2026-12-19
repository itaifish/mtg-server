use super::tests_support::{add_mana, game, in_hand, object, permanent, resolve, ALICE, BOB};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{Color, ManaType};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const WEAR_MODE: u32 = 0;
const FUSED_MODE: u32 = 2;

fn cast_modes(state: &mut GameState, wear_tear: ObjectId, mode: u32, targets: &[ObjectId]) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: wear_tear,
            modes: Some(vec![mode]),
            targets: Some(targets.iter().copied().map(object).collect()),
            ..Default::default()
        },
    )
    .unwrap();
}

fn colors(state: &GameState, object_id: ObjectId) -> Vec<Color> {
    state.effective_card(object_id).unwrap().colors
}

// CR 709.3b: Wear, cast as a single half, is a red spell with mana value 2.
#[test]
fn wear_cast_alone_is_red_with_mana_value_two() {
    let mut state = game();
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_modes(&mut state, wear_tear, WEAR_MODE, &[stone]);

    assert_eq!(state.mana_value(wear_tear), 2);
    assert_eq!(colors(&state, wear_tear), [Color::Red]);
}

// CR 709.4d: a fused split spell has the combined characteristics of both
// halves.
#[test]
fn fused_wear_tear_is_red_and_white_with_mana_value_three() {
    let mut state = game();
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let noon = permanent(&mut state, BOB, "High Noon");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::Red, 2);
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_modes(&mut state, wear_tear, FUSED_MODE, &[stone, noon]);

    assert_eq!(state.mana_value(wear_tear), 3);
    assert_eq!(colors(&state, wear_tear), [Color::White, Color::Red]);
    resolve(&mut state);
    assert_eq!(
        state.find_zone(stone).map(|(zone, _)| zone),
        Some(ZoneType::Graveyard)
    );
    assert_eq!(
        state.find_zone(noon).map(|(zone, _)| zone),
        Some(ZoneType::Graveyard)
    );
}

// CR 709.4: in every zone but the stack the card has both halves.
#[test]
fn wear_tear_in_hand_has_both_colors_and_mana_value_three() {
    let mut state = game();
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");

    assert_eq!(state.mana_value(wear_tear), 3);
    assert_eq!(colors(&state, wear_tear), [Color::Red, Color::White]);
}

// CR 709.3b: Sanctifier en-Vec exiles the red Wear as it leaves the stack.
#[test]
fn sanctifier_exiles_wear_cast_alone() {
    let mut state = game();
    permanent(&mut state, ALICE, "Sanctifier en-Vec");
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let wear_tear = in_hand(&mut state, ALICE, "Wear // Tear");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_modes(&mut state, wear_tear, WEAR_MODE, &[stone]);
    resolve(&mut state);

    assert_eq!(
        state.find_zone(wear_tear).map(|(zone, _)| zone),
        Some(ZoneType::Exile)
    );
}
