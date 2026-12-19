use super::allosaurus::{holds_back, plan_answer, plays_the_plan};
use super::decisions::submit;
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, registered};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const RIDER: &str = "Allosaurus Rider";
const PACT: &str = "Summoner's Pact";
const NEOFORM: &str = "Neoform";
const GHALTA: &str = "Ghalta, Stampede Tyrant";
const FOREST: &str = "Forest";
/// {2}{G}{G}, the upkeep payment of Summoner's Pact.
const PACT_UPKEEP_LANDS: usize = 4;

fn plan_game() -> GameState {
    let mut state = main_phase_game();
    in_library(&mut state, RIDER);
    state
}

fn in_library(state: &mut GameState, name: &str) -> ObjectId {
    let id = in_hand(state, ALICE, registered(name));
    let zones = state.player_zones.get_mut(ALICE).unwrap();
    zones.hand.remove(&id);
    zones.library.push(id);
    id
}

fn forests(state: &mut GameState, count: usize) {
    for _ in 0..count {
        on_battlefield(state, ALICE, registered(FOREST));
    }
}

fn cast(state: &mut GameState, object_id: ObjectId) {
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
}

#[test]
fn a_player_with_allosaurus_rider_plays_the_plan() {
    let state = plan_game();

    assert!(plays_the_plan(&state, ALICE));
    assert!(!plays_the_plan(&state, BOB));
}

#[test]
fn the_plan_holds_a_pact_it_could_not_pay_for_next_upkeep() {
    let mut state = plan_game();
    forests(&mut state, PACT_UPKEEP_LANDS - 1);
    let pact = in_hand(&mut state, ALICE, registered(PACT));

    assert!(holds_back(&state, ALICE, pact));
}

#[test]
fn the_plan_casts_a_pact_it_can_pay_for_with_tapped_lands() {
    let mut state = plan_game();
    forests(&mut state, PACT_UPKEEP_LANDS);
    let lands: Vec<ObjectId> = state.battlefield.iter().copied().collect();
    for land in lands {
        state.objects.get_mut(&land).unwrap().tapped = true;
    }
    let pact = in_hand(&mut state, ALICE, registered(PACT));

    assert!(!holds_back(&state, ALICE, pact));
}

#[test]
fn the_plan_holds_neoform_until_a_sacrifice_finds_a_payoff() {
    let mut state = plan_game();
    let neoform = in_hand(&mut state, ALICE, registered(NEOFORM));
    assert!(holds_back(&state, ALICE, neoform));

    on_battlefield(&mut state, ALICE, registered(RIDER));
    assert!(
        holds_back(&state, ALICE, neoform),
        "no payoff in the library"
    );

    in_library(&mut state, GHALTA);
    assert!(!holds_back(&state, ALICE, neoform));
}

#[test]
fn a_player_without_the_plan_holds_nothing_back() {
    let mut state = main_phase_game();
    let pact = in_hand(&mut state, BOB, registered(PACT));

    assert!(!holds_back(&state, BOB, pact));
}

#[test]
fn the_plan_sacrifices_the_creature_that_finds_a_payoff() {
    let mut state = plan_game();
    in_library(&mut state, GHALTA);
    on_battlefield(&mut state, ALICE, registered("Endurance"));
    let rider = on_battlefield(&mut state, ALICE, registered(RIDER));
    let neoform = in_hand(&mut state, ALICE, registered(NEOFORM));
    let pool = &mut state.get_player_mut(ALICE).unwrap().mana_pool;
    pool.add(ManaType::Green, 1);
    pool.add(ManaType::Blue, 1);
    cast(&mut state, neoform);

    let decision = state.pending_decision.clone().unwrap();
    assert_eq!(
        plan_answer(&state, &decision),
        Some(DecisionAnswer::Objects(vec![SpellTarget::Object(rider)]))
    );
}

#[test]
fn the_plan_casts_allosaurus_rider_for_its_alternative_cost() {
    let mut state = plan_game();
    let rider = in_hand(&mut state, ALICE, registered(RIDER));
    in_hand(&mut state, ALICE, registered(PACT));
    in_hand(&mut state, ALICE, registered(NEOFORM));
    in_hand(&mut state, ALICE, registered("Nourishing Shoal"));
    cast(&mut state, rider);

    let decision = state.pending_decision.clone().unwrap();
    let answer = plan_answer(&state, &decision).unwrap();
    submit(&mut state, &decision, answer).unwrap();

    let decision = state.pending_decision.clone().unwrap();
    let DecisionKind::ChooseObjects { legal, .. } = &decision.kind else {
        panic!("expected the cards to exile, got {:?}", decision.kind);
    };
    assert_eq!(legal.len(), 3);
    let Some(DecisionAnswer::Objects(exiled)) = plan_answer(&state, &decision) else {
        panic!("expected cards to exile");
    };
    let names: Vec<&str> = exiled
        .iter()
        .map(|target| match target {
            SpellTarget::Object(id) => state.objects[id].definition.name.as_str(),
            SpellTarget::Player(_) => "",
        })
        .collect();
    assert_eq!(names, vec!["Nourishing Shoal", PACT]);
}

#[test]
fn floating_mana_does_not_pay_for_the_next_upkeep() {
    let mut state = plan_game();
    forests(&mut state, PACT_UPKEEP_LANDS - 1);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Green, 1);
    let pact = in_hand(&mut state, ALICE, registered(PACT));

    assert!(holds_back(&state, ALICE, pact));
}
