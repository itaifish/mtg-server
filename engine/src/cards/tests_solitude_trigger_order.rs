use super::tests_blink_support::cast_way;
use super::tests_support::{
    add_mana, answer, game, graveyard, in_hand, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::etb::EVOKE_SACRIFICE;
use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::mana::ManaType;
use crate::game::stack::StackEntryKind;
use crate::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind, GameState};

const SOLITUDE: &str = "Solitude";
const EVOKE: CastWay = CastWay::Alternative(0);
const SOLITUDE_MANA: u32 = 5;
const TWO_TRIGGERS: usize = 2;

struct Evoked {
    state: GameState,
    solitude: ObjectId,
    bears: ObjectId,
}

fn evoke_solitude() -> Evoked {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let lions = in_hand(&mut state, ALICE, "Savannah Lions");
    let solitude = in_hand(&mut state, ALICE, SOLITUDE);
    add_mana(&mut state, ALICE, ManaType::White, SOLITUDE_MANA);
    cast_way(&mut state, ALICE, solitude, EVOKE, vec![]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(lions)]),
    );
    resolve(&mut state);
    Evoked {
        state,
        solitude,
        bears,
    }
}

fn order_options(state: &GameState) -> Vec<String> {
    let decision = state.pending_decision.as_ref().expect("a decision");
    assert!(matches!(
        decision.continuation.answer,
        AnswerContinuation::TriggerFirst { .. }
    ));
    let DecisionKind::ChooseMode { min, max, options } = &decision.kind else {
        panic!("expected a choice of one ability, got {:?}", decision.kind);
    };
    assert_eq!((*min, *max), (1, 1));
    options.clone()
}

fn option_where(options: &[String], is_sacrifice: bool) -> u32 {
    let index = options
        .iter()
        .position(|option| option.ends_with(EVOKE_SACRIFICE) == is_sacrifice)
        .expect("the ability is an option");
    u32::try_from(index).unwrap()
}

fn top_description(state: &GameState) -> String {
    match &state.stack.entries().last().expect("an ability").kind {
        StackEntryKind::Ability { description, .. } => description.clone(),
        StackEntryKind::Spell { .. } => panic!("expected an ability on top"),
    }
}

// CR 603.3b
#[test]
fn the_controller_orders_the_two_enter_abilities_of_an_evoked_solitude() {
    let evoked = evoke_solitude();

    let decision = evoked.state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    let options = order_options(&evoked.state);
    assert_eq!(options.len(), TWO_TRIGGERS);
    assert!(options.iter().all(|option| option.starts_with(SOLITUDE)));
    assert!(evoked.state.stack.is_empty());
}

#[test]
fn the_ability_put_on_the_stack_first_resolves_last() {
    let mut evoked = evoke_solitude();
    let sacrifice = option_where(&order_options(&evoked.state), true);

    answer(
        &mut evoked.state,
        ALICE,
        DecisionAnswer::Modes(vec![sacrifice]),
    );
    answer(
        &mut evoked.state,
        ALICE,
        DecisionAnswer::Objects(vec![object(evoked.bears)]),
    );

    assert_eq!(evoked.state.stack.len(), TWO_TRIGGERS);
    assert_ne!(top_description(&evoked.state), EVOKE_SACRIFICE);
    resolve(&mut evoked.state);
    assert!(evoked.state.exile.contains(&evoked.bears));
    assert!(evoked.state.battlefield.contains(&evoked.solitude));
    resolve(&mut evoked.state);
    assert!(graveyard(&evoked.state, ALICE).contains(&evoked.solitude));
}

#[test]
fn the_exile_put_on_the_stack_first_lets_the_sacrifice_resolve_first() {
    let mut evoked = evoke_solitude();
    let exile = option_where(&order_options(&evoked.state), false);

    answer(&mut evoked.state, ALICE, DecisionAnswer::Modes(vec![exile]));
    answer(
        &mut evoked.state,
        ALICE,
        DecisionAnswer::Objects(vec![object(evoked.bears)]),
    );

    assert_eq!(top_description(&evoked.state), EVOKE_SACRIFICE);
    resolve(&mut evoked.state);
    assert!(graveyard(&evoked.state, ALICE).contains(&evoked.solitude));
    resolve(&mut evoked.state);
    assert!(evoked.state.exile.contains(&evoked.bears));
}
