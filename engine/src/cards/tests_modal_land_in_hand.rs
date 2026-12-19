use super::tests_affinity_support::is_on_battlefield;
use super::tests_support::{answer, game, hand, in_hand, life, ALICE};
use crate::engine::actions::play_land;
use crate::game::card::CardType;
use crate::game::state::DecisionAnswer;

const FRONT_FACE: &str = "Sink into Stupor";
const LAND_FACE: &str = "Soporific Springs";
const SPRINGS_LIFE_PAYMENT: i32 = 3;

// CR 712.8a: while the land waits in the hand for the life payment, the card
// has only its front face. CR 712.12: it enters with the land face up.
#[test]
fn sink_into_stupor_keeps_its_front_face_in_hand_while_the_payment_waits() {
    let mut state = game();
    let card = in_hand(&mut state, ALICE, FRONT_FACE);
    let before = life(&state, ALICE);

    play_land(&mut state, ALICE, card).unwrap();

    assert!(state.pending_decision.is_some());
    assert!(hand(&state, ALICE).contains(&card));
    assert_eq!(state.objects[&card].definition.name, FRONT_FACE);
    assert!(state
        .effective_card(card)
        .is_some_and(|card| !card.card_types.contains(&CardType::Land)));
    assert_eq!(state.lands_played_this_turn, 0);

    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(is_on_battlefield(&state, card));
    assert_eq!(state.objects[&card].definition.name, LAND_FACE);
    assert!(!state.objects[&card].tapped);
    assert_eq!(life(&state, ALICE), before - SPRINGS_LIFE_PAYMENT);
    assert_eq!(state.lands_played_this_turn, 1);
}
