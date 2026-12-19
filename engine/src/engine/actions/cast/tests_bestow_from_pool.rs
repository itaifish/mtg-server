use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, object_targets, on_battlefield, registered, ALICE,
};
use crate::game::card::CardDefinition;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;

const PHOENIX: &str = "Detective's Phoenix";
const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
/// {R}, the mana of the bestow cost.
const BESTOW_MANA: u32 = 1;

/// Detective's Phoenix with a bestow cost of mana alone, so the cast asks
/// for no evidence.
fn bestow_without_evidence() -> CardDefinition {
    let mut definition = registered(PHOENIX);
    for cost in &mut definition.casting.alternative_costs {
        cost.components.clear();
    }
    definition
}

#[test]
fn a_bestowed_cast_with_an_empty_payment_pays_from_the_pool() {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, bestow_without_evidence());
    let enchanted = on_battlefield(&mut state, ALICE, creature(2, 2));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, BESTOW_MANA);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            payment: Some(vec![]),
            targets: Some(object_targets(&[enchanted])),
            way: Some(BESTOW_FROM_HAND),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    let entry = state.stack.entry(phoenix).unwrap();
    assert_eq!(entry.targets, object_targets(&[enchanted]));
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Red),
        0
    );
}
