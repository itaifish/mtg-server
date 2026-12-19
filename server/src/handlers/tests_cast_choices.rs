use mtg_engine::cards::card_by_name;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_object, add_to_hand, two_player_game};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model::{
    ActionInput, CastSpellAction, ChooseModeAnswer, MakeChoiceAction, ManaTypeEnum, ObjectTarget,
    SpellTarget, SymbolPaymentEntry,
};

use super::gameplay::apply_action;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const DESTROY_ENCHANTMENT_MODE: i32 = 1;

struct Fixture {
    state: GameState,
    charm: u64,
    enchantment: u64,
}

/// Alice holds Thraben Charm with {W}{W} in her pool, and Bob controls an
/// enchantment.
fn fixture() -> Fixture {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let charm = add_to_hand(&mut state, "Thraben Charm", ALICE);
    let enchantment = add_object(&mut state, BOB, card_by_name("Blood Moon").unwrap().clone());
    state.battlefield.insert(enchantment);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::White, 2);
    Fixture {
        state,
        charm,
        enchantment,
    }
}

fn white() -> SymbolPaymentEntry {
    SymbolPaymentEntry {
        paid_with: vec![ManaTypeEnum::White],
    }
}

fn cast(fixture: &Fixture, mode_choices: Option<Vec<i32>>) -> ActionInput {
    let target = SpellTarget::Object(ObjectTarget {
        object_id: fixture.enchantment as i64,
    });
    ActionInput::CastSpell(CastSpellAction {
        object_id: fixture.charm as i64,
        mana_payment: vec![white(), white()],
        targets: mode_choices.as_ref().map(|_| vec![target]),
        mode_choices,
        x: None,
        cast_way: None,
        optional_costs: None,
    })
}

#[test]
fn a_cast_with_its_modes_goes_on_the_stack_and_passes_priority() {
    let mut fixture = fixture();
    let action = cast(&fixture, Some(vec![DESTROY_ENCHANTMENT_MODE]));

    apply_action(&mut fixture.state, ALICE, &action, false).unwrap();

    assert!(fixture.state.stack.contains(&fixture.charm));
    assert!(fixture.state.pending_decision.is_none());
    assert!(fixture.state.has_priority(BOB));
}

#[test]
fn a_cast_without_its_modes_waits_on_the_choice_of_the_caster() {
    let mut fixture = fixture();
    let action = cast(&fixture, None);

    apply_action(&mut fixture.state, ALICE, &action, false).unwrap();

    // The caster keeps priority until the cast is finished.
    let decision = fixture.state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, ALICE);
    assert!(fixture.state.stack.is_empty());

    let choose_mode = ActionInput::MakeChoice(MakeChoiceAction::ChooseMode(ChooseModeAnswer {
        indices: vec![DESTROY_ENCHANTMENT_MODE],
    }));
    apply_action(&mut fixture.state, ALICE, &choose_mode, false).unwrap();
    assert!(fixture.state.pending_decision.is_some());
}
