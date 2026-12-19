use super::tests_support::{add_mana, game, in_hand, resolve, ALICE};
use crate::engine::actions::cast_spell_with;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};

fn payment(mana: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }]
}

// CR 614.12, 614.1c: "As this artifact enters" is a replacement effect, so
// the name is chosen before the Flute is on the battlefield, not by a trigger.
#[test]
fn disruptor_flute_chooses_its_name_as_it_enters() {
    let mut state = game();
    let flute = in_hand(&mut state, ALICE, "Disruptor Flute");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: flute,
            payment: Some(payment(ManaType::Colorless, 2)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    // CR 608.3: the Flute is still on the stack while its name is chosen.
    assert!(
        state.stack.contains(&flute) && state.stack.len() == 1,
        "no trigger may sit between entering and the name"
    );
    assert!(state.pending_decision.is_some());
}
