use mtg_engine::cards::tests_support::{
    answer, game, hand, in_graveyard, in_hand, in_library, object, permanent, resolve, ALICE, BOB,
};
use mtg_engine::engine::actions::activate_ability;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::{DecisionAnswer, DecisionKind, GameState};
use mtg_engine::game::zone::ZoneType;

use crate::conversions::game_state_output;

const KARN: &str = "Karn, the Great Creator";
const KARN_MINUS_TWO: usize = 1;
const MIND_STONE: &str = "Mind Stone";
const GRIZZLY_BEARS: &str = "Grizzly Bears";

fn exiled(state: &mut GameState, id: ObjectId) -> ObjectId {
    state.move_object(id, ZoneType::Exile);
    id
}

fn wish_choices(state: &GameState) -> Vec<ObjectId> {
    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the wish choice");
    };
    state
        .objects
        .keys()
        .copied()
        .filter(|id| legal.contains(&object(*id)))
        .collect()
}

/// Karn's -2 takes "a face-up artifact card you own in exile".
#[test]
fn karn_minus_two_offers_an_exiled_artifact_its_controller_owns() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, KARN);
    let stone = permanent(&mut state, ALICE, MIND_STONE);
    exiled(&mut state, stone);
    let bears = in_hand(&mut state, ALICE, GRIZZLY_BEARS);
    exiled(&mut state, bears);
    let theirs = permanent(&mut state, BOB, MIND_STONE);
    exiled(&mut state, theirs);

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(wish_choices(&state), [stone]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(stone)]),
    );
    assert!(hand(&state, ALICE).contains(&stone));
    assert!(!state.exile.contains(&stone));
}

/// CR 406.3: an exiled card is face up, so every player sees it. Karn's -2
/// relies on this: it offers every artifact card its controller owns in
/// exile. An effect that exiles face down needs a filter there.
#[test]
fn a_card_exiled_from_any_zone_is_face_up_for_every_viewer() {
    let mut state = game();
    let from_battlefield = permanent(&mut state, ALICE, MIND_STONE);
    let from_hand = in_hand(&mut state, ALICE, MIND_STONE);
    let from_graveyard = in_graveyard(&mut state, ALICE, MIND_STONE);
    let from_library = in_library(&mut state, ALICE, &[MIND_STONE])[0];
    let cards = [from_battlefield, from_hand, from_graveyard, from_library];
    for card in cards {
        exiled(&mut state, card);
    }

    for viewer in [None, Some(ALICE), Some(BOB)] {
        let shown = game_state_output(&state, viewer).exile.unwrap();
        for card in cards {
            let info = shown
                .iter()
                .find(|info| info.object_id == i64::try_from(card).unwrap())
                .unwrap();
            assert_eq!(info.name, MIND_STONE);
        }
    }

    let karn = permanent(&mut state, ALICE, KARN);
    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(wish_choices(&state), cards);
}
