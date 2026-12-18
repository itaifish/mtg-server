use super::tests_support::{add_mana, game, in_graveyard, in_hand, permanent, ALICE};
use super::tests_valakut_retrace::alice_has_the_emblem;
use super::tests_valakut_support::MOUNTAIN;
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionKind, GameState};

/// {W}{U}, flashback {1}{W}{U}.
const MENDING: &str = "Faithful Mending";
/// {4}{W}, evoke by exiling a white card from the hand.
const SOLITUDE: &str = "Solitude";
const PLAINS: &str = "Plains";
const SOLITUDE_MANA: usize = 5;
const RETRACE_OPTION: &str = "Retrace {W}{U}, cast from your graveyard by discarding a land card";
const FLASHBACK_OPTION: &str = "Flashback {1}{W}{U}";
const MANA_COST_OPTION: &str = "Mana cost {3}{W}{W}";

/// Casts the card with no cast way, so the server asks for one, and
/// returns the options of that question.
fn way_options(state: &mut GameState, object_id: ObjectId) -> Vec<String> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    let decision = state.pending_decision.as_ref().expect("the way question");
    match &decision.kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("not a way question: {other:?}"),
    }
}

// CR 702.81a: the option for the retrace cast says that it is cast from
// the graveyard by discarding a land card.
#[test]
fn the_way_question_names_the_retrace_cast_and_its_discard() {
    let mut state = game();
    alice_has_the_emblem(&mut state);
    let mending = in_graveyard(&mut state, ALICE, MENDING);
    in_hand(&mut state, ALICE, MOUNTAIN);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    let options = way_options(&mut state, mending);

    assert_eq!(options, vec![RETRACE_OPTION, FLASHBACK_OPTION]);
}

// CR 601.2b: a card cast from the hand for its mana cost keeps the label
// of the mana cost.
#[test]
fn the_way_question_of_a_card_in_hand_names_its_mana_cost() {
    let mut state = game();
    let solitude = in_hand(&mut state, ALICE, SOLITUDE);
    in_hand(&mut state, ALICE, SOLITUDE);
    for _ in 0..SOLITUDE_MANA {
        permanent(&mut state, ALICE, PLAINS);
    }

    let options = way_options(&mut state, solitude);

    assert_eq!(options.first().map(String::as_str), Some(MANA_COST_OPTION));
}
