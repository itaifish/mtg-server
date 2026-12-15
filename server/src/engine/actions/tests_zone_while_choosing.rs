use super::activate::activate_ability;
use super::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE,
};
use super::{cast_spell_with, resolve_choice};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::stack_library;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const ARID_MESA: &str = "Arid Mesa";
const SACRED_FOUNDRY: &str = "Sacred Foundry";
const DISRUPTOR_FLUTE: &str = "Disruptor Flute";
const GALVANIC_DISCHARGE: &str = "Galvanic Discharge";
const FLUTE_COST: u32 = 2;

fn zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

fn pay(mana_type: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana_type; amount as usize],
    }]
}

fn add_mana(state: &mut GameState, mana_type: ManaType, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(mana_type, amount);
}

fn search_choice_for(state: &GameState, name: &str) -> u32 {
    let options = match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected the search choice, got {other:?}"),
    };
    let index = options
        .iter()
        .position(|option| option.contains(name))
        .unwrap_or_else(|| panic!("{name} is not in {options:?}"));
    u32::try_from(index).unwrap()
}

/// CR 400.1, 701.24b: a fetched shock land is in the library while its
/// controller decides whether to pay 2 life, then enters the battlefield.
#[test]
fn a_fetched_shock_land_stays_in_the_library_while_its_payment_is_chosen() {
    let mut state = main_phase_game();
    let mesa = on_battlefield(&mut state, ALICE, registered(ARID_MESA));
    let foundry = stack_library(&mut state, ALICE, &[SACRED_FOUNDRY, "Plains"])[0];

    activate_ability(&mut state, ALICE, mesa, 0, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();
    let choice = search_choice_for(&state, SACRED_FOUNDRY);
    resolve_choice(&mut state, ALICE, DecisionAnswer::Modes(vec![choice])).unwrap();

    assert!(matches!(
        state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind),
        Some(DecisionKind::YesNo)
    ));
    assert_eq!(zone(&state, foundry), Some(ZoneType::Library));

    resolve_choice(&mut state, ALICE, DecisionAnswer::YesNo(true)).unwrap();

    assert_eq!(zone(&state, foundry), Some(ZoneType::Battlefield));
    assert!(!state.player_zones[ALICE].library.contains(&foundry));
}

/// CR 608.3, 614.12: Disruptor Flute is on the stack while its name is
/// chosen, and on the battlefield afterwards.
#[test]
fn a_permanent_spell_stays_on_the_stack_while_it_asks_as_it_enters() {
    let mut state = main_phase_game();
    let flute = in_hand(&mut state, ALICE, registered(DISRUPTOR_FLUTE));
    add_mana(&mut state, ManaType::Colorless, FLUTE_COST);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: flute,
            payment: Some(pay(ManaType::Colorless, FLUTE_COST)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();

    pass_all(&mut state).unwrap();

    assert!(state.pending_decision.is_some());
    assert_eq!(zone(&state, flute), Some(ZoneType::Stack));
}

/// CR 608.2n: Galvanic Discharge is on the stack while its controller
/// chooses how much energy to pay, and goes to the graveyard afterwards.
#[test]
fn an_instant_stays_on_the_stack_while_it_asks_during_resolution() {
    let mut state = main_phase_game();
    let target = on_battlefield(&mut state, ALICE, creature(3, 3));
    let discharge = in_hand(&mut state, ALICE, registered(GALVANIC_DISCHARGE));
    add_mana(&mut state, ManaType::Red, 1);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: discharge,
            payment: Some(pay(ManaType::Red, 1)),
            targets: Some(vec![SpellTarget::Object(target)]),
            ..Default::default()
        },
    )
    .unwrap();

    pass_all(&mut state).unwrap();

    let max = match state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    {
        Some(DecisionKind::ChooseNumber { max, .. }) => *max,
        other => panic!("expected the energy choice, got {other:?}"),
    };
    assert_eq!(zone(&state, discharge), Some(ZoneType::Stack));

    resolve_choice(&mut state, ALICE, DecisionAnswer::Number(max)).unwrap();

    assert_eq!(zone(&state, discharge), Some(ZoneType::Graveyard));
    assert!(state.stack.is_empty());
}
