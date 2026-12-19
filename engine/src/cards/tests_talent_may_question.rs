//! A "you may" trigger asks its choice as a question.

use super::tests_support::{add_mana, cast, game, in_hand, permanent, player, resolve, ALICE, BOB};
use crate::game::mana::ManaType;
use crate::game::state::DecisionKind;

const TALENT: &str = "Artist's Talent";
const BOLT: &str = "Lightning Bolt";
const DISCARDED: &str = "Mountain";
const ONE_RED: u32 = 1;
const TALENT_QUESTION: &str = "Discard a card? If you do, draw a card.";

#[test]
fn artists_talent_asks_whether_to_discard_a_card() {
    let mut state = game();
    permanent(&mut state, ALICE, TALENT);
    in_hand(&mut state, ALICE, DISCARDED);
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_RED);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();

    resolve(&mut state);

    let decision = state.pending_decision.as_ref().expect("the may choice");
    assert_eq!(decision.kind, DecisionKind::YesNo);
    assert_eq!(decision.prompt, TALENT_QUESTION);
}
