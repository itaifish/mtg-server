use mtg_engine::cards::tests_belcher_support::{payments, BLOOM, ISLAND, TRAINER};
use mtg_engine::cards::tests_support::{answer, game, in_hand, permanent, ALICE};
use mtg_engine::engine::actions::cast::OPTIONAL_COSTS_UNPAID;
use mtg_engine::engine::actions::{activate_mana_ability, cast_spell_with};
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::{DecisionAnswer, DecisionKind, GameState};

use crate::conversions::legal_action_info;

const OFFSPRING: u32 = 0;
const LANDS: usize = 3;
const ISLAND_MANA_ABILITY: usize = 0;
const BLOOM_BLUE_ABILITY: usize = 1;
const BLOOM_MANA: u32 = 3;
/// {1}{U} and offspring {4}.
const TOTAL_WITH_OFFSPRING: [&str; 3] = ["{1}", "{U}", "{4}"];

/// Alice has Thundertrap Trainer in hand, Lotus Bloom and three Islands.
/// Bloom's three mana and the lands pay {1}{U} and offspring {4}.
fn trainer_with_bloom(state: &mut GameState) -> (ObjectId, ObjectId, Vec<ObjectId>) {
    let trainer = in_hand(state, ALICE, TRAINER);
    let bloom = permanent(state, ALICE, BLOOM);
    let islands = (0..LANDS)
        .map(|_| permanent(state, ALICE, ISLAND))
        .collect();
    (trainer, bloom, islands)
}

fn cast_trainer(
    state: &mut GameState,
    trainer: ObjectId,
    optional_costs: Option<Vec<u32>>,
    payment: Vec<(ManaType, u32)>,
) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: trainer,
            targets: Some(vec![]),
            payment: Some(payments(&payment)),
            optional_costs,
            ..Default::default()
        },
    )
    .unwrap();
}

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

// CR 601.2b, 601.2g: Lotus Bloom is a mana ability the player may activate
// for the cost, so the cast action offers offspring with its total.
#[test]
fn the_cast_action_offers_offspring_that_lotus_bloom_helps_pay() {
    let mut state = game();
    let (trainer, _, _) = trainer_with_bloom(&mut state);

    let action = for_player(&state, ALICE)
        .into_iter()
        .find(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == trainer))
        .expect("Thundertrap Trainer is castable");
    let offers = legal_action_info(action, &state)
        .optional_costs
        .expect("offspring is offered");

    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].index, OFFSPRING as i32);
    assert_eq!(offers[0].total_mana_cost, TOTAL_WITH_OFFSPRING);
}

// CR 601.2b, 601.2h: offspring announced with the cast is paid with Bloom's
// mana and the lands.
#[test]
fn offspring_announced_with_the_cast_is_paid_with_lotus_bloom() {
    let mut state = game();
    let (trainer, bloom, islands) = trainer_with_bloom(&mut state);
    activate_mana_ability(&mut state, ALICE, bloom, BLOOM_BLUE_ABILITY).unwrap();
    for island in &islands {
        activate_mana_ability(&mut state, ALICE, *island, ISLAND_MANA_ABILITY).unwrap();
    }

    cast_trainer(
        &mut state,
        trainer,
        Some(vec![OFFSPRING]),
        vec![
            (ManaType::Blue, 1),
            (ManaType::Blue, 1),
            (ManaType::Blue, BLOOM_MANA + 1),
        ],
    );

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&trainer));
    let record = state.cast_record(trainer).unwrap();
    assert_eq!(record.optional_costs, vec![OFFSPRING]);
}

// CR 601.2b: a cast without the announcement asks about offspring though
// only Lotus Bloom's mana makes it payable.
#[test]
fn a_cast_without_the_announcement_asks_about_offspring() {
    let mut state = game();
    let (trainer, _, islands) = trainer_with_bloom(&mut state);
    for island in &islands[..2] {
        activate_mana_ability(&mut state, ALICE, *island, ISLAND_MANA_ABILITY).unwrap();
    }

    cast_trainer(
        &mut state,
        trainer,
        None,
        vec![(ManaType::Blue, 1), (ManaType::Blue, 1)],
    );

    let decision = state
        .pending_decision
        .as_ref()
        .expect("the offspring offer");
    assert!(matches!(decision.kind, DecisionKind::ChooseMode { .. }));
}

// CR 732.1: the server taps no Lotus Bloom for the cost, so offspring chosen
// during the cast without Bloom's mana in the pool undoes the cast, and the
// log names the optional cost.
#[test]
fn offspring_chosen_without_the_mana_for_it_undoes_the_cast() {
    let mut state = game();
    let (trainer, bloom, islands) = trainer_with_bloom(&mut state);
    for island in &islands[..2] {
        activate_mana_ability(&mut state, ALICE, *island, ISLAND_MANA_ABILITY).unwrap();
    }
    cast_trainer(
        &mut state,
        trainer,
        None,
        vec![(ManaType::Blue, 1), (ManaType::Blue, 1)],
    );

    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![OFFSPRING]));

    assert!(state.is_in_hand(ALICE, trainer));
    assert!(state.battlefield.contains(&bloom));
    let expected = format!("Alice's spell was not cast: {OPTIONAL_COSTS_UNPAID}");
    assert!(log(&state).contains(&expected), "{:?}", log(&state));
}
