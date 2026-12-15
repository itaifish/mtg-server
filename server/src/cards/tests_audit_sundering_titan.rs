use super::tests_support::{add_mana, game, in_hand, object, permanent, resolve, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

fn payment(mana: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }]
}

fn in_zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

// "Choose a land of each basic land type": one land can be chosen for each
// of its types.
#[test]
fn sundering_titan_destroys_a_lone_sacred_foundry() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let titan = in_hand(&mut state, ALICE, "Sundering Titan");
    add_mana(&mut state, ALICE, ManaType::Colorless, 8);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: titan,
            payment: Some(payment(ManaType::Colorless, 8)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    resolve(&mut state);
    let answered = resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(foundry)]),
    )
    .is_ok()
        || resolve_choice(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(foundry), object(foundry)]),
        )
        .is_ok();

    assert!(
        answered,
        "the only land must be choosable for both of its types"
    );
    assert_eq!(in_zone(&state, foundry), Some(ZoneType::Graveyard));
}
