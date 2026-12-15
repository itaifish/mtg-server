use super::tests_support::{
    add_mana, answer, cast, game, in_hand, player, resolve, tokens_named, ALICE, BOB,
};
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

const OFFICER_MODE: u32 = 1;

// CR 700.2b, 603.3c: the modes of a triggered ability are chosen as it is
// put on the stack, so "no cards in hand" is read then. Emptying the hand
// afterwards changes nothing.
#[test]
fn captain_kirk_reads_the_hand_when_the_trigger_goes_on_the_stack() {
    let mut state = game();
    let kirk = in_hand(&mut state, ALICE, "Captain James T. Kirk");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    cast(&mut state, ALICE, kirk, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.stack.is_empty(), "the modes come before the stack");
    let decision = state.pending_decision.as_ref().expect("the mode choice");
    assert!(
        matches!(decision.kind, DecisionKind::ChooseMode { max: 1, .. }),
        "Alice had a card in hand when the trigger went on the stack: {:?}",
        decision.kind
    );
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![OFFICER_MODE]));
    assert_eq!(state.stack.len(), 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(
        state.pending_decision.is_none(),
        "no modes are chosen as the trigger resolves"
    );
    assert!(state.stack.is_empty());
    assert_eq!(tokens_named(&state, "Officer").len(), 1);
}
