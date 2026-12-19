use std::collections::BTreeSet;

use mtg_engine::cards::tests_support::{
    add_mana, answer, cast, game, graveyard, in_hand, object, player, resolve, ALICE, BOB,
};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{DecisionAnswer, GameState};
use mtg_server_sdk::model as api;

use crate::conversions::{pending_decision_info, ConvertInto};

const THOUGHTSEIZE: &str = "Thoughtseize";
const BOLT: &str = "Lightning Bolt";
const TARN: &str = "Scalding Tarn";
const HEATH: &str = "Windswept Heath";

struct Revealed {
    state: GameState,
    bolt: ObjectId,
    lands: Vec<ObjectId>,
}

/// CR 701.20a: Alice's Thoughtseize makes Bob reveal Lightning Bolt and
/// two lands.
fn revealed() -> Revealed {
    let mut state = game();
    let thoughtseize = in_hand(&mut state, ALICE, THOUGHTSEIZE);
    let bolt = in_hand(&mut state, BOB, BOLT);
    let lands = vec![
        in_hand(&mut state, BOB, TARN),
        in_hand(&mut state, BOB, HEATH),
    ];
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    cast(&mut state, ALICE, thoughtseize, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    Revealed { state, bolt, lands }
}

fn choose_objects(state: &GameState) -> api::ChooseObjectsDecision {
    let decision = state.pending_decision.as_ref().expect("a choice");
    let api::Decision::ChooseObjects(choose) = pending_decision_info(state, decision).decision
    else {
        panic!("expected a choice of objects");
    };
    choose
}

fn ids(cards: &[api::CardInfo]) -> BTreeSet<i64> {
    cards.iter().map(|card| card.object_id).collect()
}

#[test]
fn the_caster_sees_every_card_of_the_revealed_hand() {
    let revealed = revealed();

    let choose = choose_objects(&revealed.state);

    let expected: BTreeSet<i64> = revealed
        .lands
        .iter()
        .chain([&revealed.bolt])
        .map(|id| *id as i64)
        .collect();
    assert_eq!(ids(&choose.cards), expected);
    assert!(choose.reveal_hidden);
}

#[test]
fn only_the_nonland_card_can_be_chosen() {
    let revealed = revealed();

    let choose = choose_objects(&revealed.state);

    let legal: Vec<api::SpellTarget> = [object(revealed.bolt)]
        .iter()
        .map(ConvertInto::convert_into)
        .collect();
    assert_eq!(choose.legal_targets, legal);
}

#[test]
fn the_log_names_the_revealed_cards() {
    let revealed = revealed();

    let log: Vec<String> = revealed
        .state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect();

    assert!(
        log.contains(&format!("Bob revealed {BOLT}, {TARN} and {HEATH}")),
        "{log:?}"
    );
}

#[test]
fn the_chosen_card_is_discarded_as_before() {
    let mut revealed = revealed();

    answer(
        &mut revealed.state,
        ALICE,
        DecisionAnswer::Objects(vec![SpellTarget::Object(revealed.bolt)]),
    );

    assert!(graveyard(&revealed.state, BOB).contains(&revealed.bolt));
}
