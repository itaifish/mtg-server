use mtg_engine::cards::tests_belcher_support::{payments, BLOOM, ISLAND, TRAINER};
use mtg_engine::cards::tests_support::{game, in_hand, permanent, ALICE};
use mtg_engine::engine::actions::{activate_mana_ability, cast_spell_with};
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use crate::conversions::legal_action_info;

const OFFSPRING: i32 = 0;
const ISLAND_MANA_ABILITY: usize = 0;
/// {1}{U}.
const LANDS_FOR_THE_MANA_COST: usize = 2;
/// {1}{U} and offspring {4}.
const LANDS_WITH_OFFSPRING: usize = 6;
/// Lotus Bloom adds three mana.
const LANDS_BESIDE_BLOOM: usize = 3;

fn islands(state: &mut GameState, count: usize) -> Vec<ObjectId> {
    (0..count)
        .map(|_| permanent(state, ALICE, ISLAND))
        .collect()
}

/// The optional costs that the cast action of `trainer` lists.
fn listed(state: &GameState, trainer: ObjectId) -> Option<Vec<api::OptionalCost>> {
    let action = for_player(state, ALICE)
        .into_iter()
        .find(|action| matches!(action, LegalAction::CastSpell { object_id, .. } if *object_id == trainer))
        .expect("Thundertrap Trainer is castable");
    legal_action_info(action, state).optional_costs
}

// CR 601.2b, 601.2g: two lands pay {1}{U} and not offspring {4} on top of
// it, so the cast action does not list offspring.
#[test]
fn offspring_is_not_listed_when_no_mana_source_pays_it() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    islands(&mut state, LANDS_FOR_THE_MANA_COST);

    assert_eq!(listed(&state, trainer), None);
}

// CR 601.2b: with six lands the total with offspring is payable.
#[test]
fn offspring_is_listed_when_the_lands_pay_the_total_with_it() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    islands(&mut state, LANDS_WITH_OFFSPRING);

    let costs = listed(&state, trainer).expect("offspring is listed");

    assert_eq!(costs.len(), 1);
    assert_eq!(costs[0].index, OFFSPRING);
}

// CR 601.2g: a mana ability that sacrifices its source pays for offspring
// like any other.
#[test]
fn offspring_is_listed_when_lotus_bloom_pays_part_of_it() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    permanent(&mut state, ALICE, BLOOM);
    islands(&mut state, LANDS_BESIDE_BLOOM);

    assert!(listed(&state, trainer).is_some());
}

// CR 601.2b: a tapped land adds nothing, so five untapped lands of six do
// not pay the total with offspring.
#[test]
fn offspring_is_not_listed_once_a_needed_land_is_tapped_for_nothing() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    let lands = islands(&mut state, LANDS_WITH_OFFSPRING);
    state.objects.get_mut(&lands[0]).unwrap().tapped = true;

    assert_eq!(listed(&state, trainer), None);
}

// CR 601.2b: a cast that announces no optional costs is not asked about an
// offspring that cannot be paid, and the creature is cast without it.
#[test]
fn a_cast_without_the_announcement_is_not_asked_about_unpayable_offspring() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    for island in islands(&mut state, LANDS_FOR_THE_MANA_COST) {
        activate_mana_ability(&mut state, ALICE, island, ISLAND_MANA_ABILITY).unwrap();
    }

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: trainer,
            targets: Some(vec![]),
            payment: Some(payments(&[(ManaType::Blue, 1), (ManaType::Blue, 1)])),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.stack.contains(&trainer));
    assert!(!state.cast_record(trainer).unwrap().was_kicked());
}
