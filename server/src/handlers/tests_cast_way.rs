use mtg_engine::engine::actions::resolve_choice;
use mtg_engine::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, object_targets, on_battlefield, registered, ALICE,
};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastChoice;
use mtg_engine::game::effect::extended::ExtendedAnswer;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::{AnswerContinuation, DecisionAnswer, GameState};
use mtg_engine::game::zone::ZoneType;
use mtg_server_sdk::model::{
    ActionInput, CastSpellAction, CastWayEnum, ManaTypeEnum, ObjectTarget, SpellTarget,
    SymbolPaymentEntry,
};

use super::gameplay::apply_action;

const PHOENIX: &str = "Detective's Phoenix";
/// Two cards with a total mana value of 6, which the bestow cost exiles.
const EVIDENCE_SIX: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];

struct Fixture {
    state: GameState,
    phoenix: ObjectId,
    creature: ObjectId,
    evidence: Vec<ObjectId>,
}

/// Alice holds Detective's Phoenix, which she can cast as a creature or
/// with bestow, and has {R} in her pool, a creature and the evidence the
/// bestow cost collects.
fn fixture() -> Fixture {
    let mut state = main_phase_game();
    let phoenix = in_hand(&mut state, ALICE, registered(PHOENIX));
    let mut evidence = vec![];
    for name in EVIDENCE_SIX {
        let card = in_hand(&mut state, ALICE, registered(name));
        state.move_object(card, ZoneType::Graveyard);
        evidence.push(card);
    }
    let creature = on_battlefield(&mut state, ALICE, creature(2, 2));
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, 1);
    Fixture {
        state,
        phoenix,
        creature,
        evidence,
    }
}

fn cast(fixture: &Fixture, cast_way: Option<CastWayEnum>) -> ActionInput {
    ActionInput::CastSpell(CastSpellAction {
        object_id: fixture.phoenix as i64,
        mana_payment: vec![SymbolPaymentEntry {
            paid_with: vec![ManaTypeEnum::Red],
        }],
        targets: Some(vec![SpellTarget::Object(ObjectTarget {
            object_id: fixture.creature as i64,
        })]),
        mode_choices: None,
        x: None,
        cast_way,
        optional_costs: None,
    })
}

fn asks_for_the_way(state: &GameState) -> bool {
    state.pending_decision.as_ref().is_some_and(|decision| {
        matches!(
            &decision.continuation.answer,
            AnswerContinuation::Extended(ExtendedAnswer::Cast {
                choice: CastChoice::Way { .. },
                ..
            })
        )
    })
}

#[test]
fn a_cast_without_a_way_asks_which_cost_to_pay() {
    let mut fixture = fixture();
    let action = cast(&fixture, None);

    apply_action(&mut fixture.state, ALICE, &action, false).unwrap();

    assert!(asks_for_the_way(&fixture.state));
}

#[test]
fn a_cast_with_bestow_is_not_asked_which_cost_to_pay() {
    let mut fixture = fixture();
    let action = cast(&fixture, Some(CastWayEnum::Bestow));

    apply_action(&mut fixture.state, ALICE, &action, false).unwrap();
    assert!(!asks_for_the_way(&fixture.state));
    resolve_choice(
        &mut fixture.state,
        ALICE,
        DecisionAnswer::Objects(object_targets(&fixture.evidence)),
    )
    .unwrap();

    let entry = fixture.state.stack.entry(fixture.phoenix).unwrap();
    assert_eq!(entry.targets, object_targets(&[fixture.creature]));
}
