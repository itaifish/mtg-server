use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, registered, ALICE};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionKind, GameState};

const RITUAL: &str = "Desperate Ritual";
/// {1}{R} for the ritual and {1}{R} for one printed splice cost.
const RITUAL_WITH_ONE_SPLICE: u32 = 4;
/// A splice cost that the pool of these tests never covers.
const DEAR_SPLICE_GENERIC: u32 = 10;

fn ritual_with_splice_cost(cost: ManaCost) -> CardDefinition {
    let mut definition = registered(RITUAL);
    definition
        .casting
        .splice
        .as_mut()
        .expect("Desperate Ritual splices onto Arcane")
        .cost = cost;
    definition
}

fn dear_splice() -> ManaCost {
    ManaCost {
        symbols: vec![
            ManaSymbol::Generic(DEAR_SPLICE_GENERIC),
            ManaSymbol::Colored(Color::Red),
        ],
    }
}

fn cast_ritual(state: &mut GameState, ritual: ObjectId) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: ritual,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
}

fn offered_splices(state: &GameState) -> (Vec<SpellTarget>, u32) {
    match &state
        .pending_decision
        .as_ref()
        .expect("a splice decision")
        .kind
    {
        DecisionKind::ChooseObjects { legal, max, .. } => (legal.clone(), *max),
        other => panic!("expected a splice decision, got {other:?}"),
    }
}

fn add_red(state: &mut GameState, amount: u32) {
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, amount);
}

#[test]
fn a_cheap_splice_is_offered_beside_one_the_caster_cannot_pay() {
    let mut state = main_phase_game();
    let ritual = in_hand(&mut state, ALICE, registered(RITUAL));
    let cheap = in_hand(&mut state, ALICE, registered(RITUAL));
    in_hand(&mut state, ALICE, ritual_with_splice_cost(dear_splice()));
    add_red(&mut state, RITUAL_WITH_ONE_SPLICE);

    cast_ritual(&mut state, ritual);

    assert_eq!(
        offered_splices(&state),
        (vec![SpellTarget::Object(cheap)], 1)
    );
}

#[test]
fn the_count_is_the_largest_set_the_pool_pays_for() {
    let mut state = main_phase_game();
    let ritual = in_hand(&mut state, ALICE, registered(RITUAL));
    let first = in_hand(&mut state, ALICE, registered(RITUAL));
    let second = in_hand(&mut state, ALICE, registered(RITUAL));
    add_red(&mut state, RITUAL_WITH_ONE_SPLICE);

    cast_ritual(&mut state, ritual);

    assert_eq!(
        offered_splices(&state),
        (
            vec![SpellTarget::Object(first), SpellTarget::Object(second)],
            1
        )
    );
}

#[test]
fn no_splice_is_asked_when_no_splice_cost_can_be_paid() {
    let mut state = main_phase_game();
    let ritual = in_hand(&mut state, ALICE, registered(RITUAL));
    in_hand(&mut state, ALICE, ritual_with_splice_cost(dear_splice()));
    add_red(&mut state, RITUAL_WITH_ONE_SPLICE);

    cast_ritual(&mut state, ritual);

    assert!(state.pending_decision.is_none());
    assert_eq!(state.stack.entries().len(), 1);
}
