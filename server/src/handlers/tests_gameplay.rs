use mtg_engine::cards::card_by_name;
use mtg_engine::cards::tokens;
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::card::CardDefinition;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_object, add_to_hand, two_player_game};
use mtg_engine::game::state::{GameState, GameStatus};
use mtg_server_sdk::model::{
    ActionInput, ActivateManaAbilityAction, CastSpellAction, ConcedeAction, KeepHandAction,
    ManaTypeEnum, ObjectTarget, PassPriorityAction, PlayLandAction, PlayerTarget, SpellTarget,
    SymbolPaymentEntry,
};

use super::gameplay::apply_action;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const NEGATIVE_ID: i64 = -1;
const BOLT_DAMAGE: i32 = 3;
const STARTING_LIFE: i32 = 20;
/// Gilded Goose's "{T}, Sacrifice a Food: Add {G}".
const GOOSE_GREEN_MANA: i32 = 5;
const GILDED_GOOSE: &str = "Gilded Goose";

fn main_phase_game() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    state
}

fn add_untapped_land(state: &mut GameState, owner: &str, name: &str) -> u64 {
    let id = add_object(state, owner, card_by_name(name).unwrap().clone());
    state.battlefield.insert(id);
    id
}

fn bolt_at(object_id: u64, target: SpellTarget) -> ActionInput {
    ActionInput::CastSpell(CastSpellAction {
        object_id: object_id as i64,
        mana_payment: vec![SymbolPaymentEntry {
            paid_with: vec![ManaTypeEnum::Red],
        }],
        targets: Some(vec![target]),
        mode_choices: None,
        x: None,
        cast_way: None,
        optional_costs: None,
    })
}

fn bob_target() -> SpellTarget {
    SpellTarget::Player(PlayerTarget {
        player_id: BOB.into(),
    })
}

fn is_illegal<T>(result: Result<T, ActionError>) -> bool {
    matches!(result, Err(ActionError::Illegal(_)))
}

#[test]
fn play_land_moves_the_land_to_the_battlefield() {
    let mut state = main_phase_game();
    let forest = add_to_hand(&mut state, "Forest", ALICE);
    let action = ActionInput::PlayLand(PlayLandAction {
        object_id: forest as i64,
    });

    apply_action(&mut state, ALICE, &action, false).unwrap();

    assert!(state.battlefield.contains(&forest));
}

#[test]
fn negative_object_id_is_rejected_before_the_engine_runs() {
    let mut state = main_phase_game();
    add_to_hand(&mut state, "Forest", ALICE);
    let actions_before = state.action_count;

    let play = ActionInput::PlayLand(PlayLandAction {
        object_id: NEGATIVE_ID,
    });
    let keep = ActionInput::KeepHand(KeepHandAction {
        cards_to_bottom: Some(vec![NEGATIVE_ID]),
    });
    let activate = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: NEGATIVE_ID,
        ability_index: 0,
        chosen_permanent: None,
        paying_for: None,
    });

    for action in [play, keep, activate] {
        assert!(is_illegal(apply_action(&mut state, ALICE, &action, false)));
    }
    assert_eq!(state.action_count, actions_before);
}

#[test]
fn negative_ability_index_is_rejected() {
    let mut state = main_phase_game();
    let mountain = add_untapped_land(&mut state, ALICE, "Mountain");
    let action = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: mountain as i64,
        ability_index: -1,
        chosen_permanent: None,
        paying_for: None,
    });

    assert!(is_illegal(apply_action(&mut state, ALICE, &action, false)));
    assert!(!state.objects[&mountain].tapped);
}

#[test]
fn activate_mana_ability_sends_the_chosen_permanent() {
    let mut state = main_phase_game();
    let goose = add_object(
        &mut state,
        ALICE,
        card_by_name(GILDED_GOOSE).unwrap().clone(),
    );
    let older = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    let newer = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    state.battlefield.extend([goose, older, newer]);

    let action = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: goose as i64,
        ability_index: GOOSE_GREEN_MANA,
        chosen_permanent: Some(newer as i64),
        paying_for: None,
    });
    apply_action(&mut state, ALICE, &action, false).unwrap();

    assert!(state.battlefield.contains(&older));
    assert!(!state.battlefield.contains(&newer));
}

#[test]
fn a_negative_chosen_permanent_is_rejected() {
    let mut state = main_phase_game();
    let goose = add_object(
        &mut state,
        ALICE,
        card_by_name(GILDED_GOOSE).unwrap().clone(),
    );
    let food = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    state.battlefield.extend([goose, food]);

    let action = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: goose as i64,
        ability_index: GOOSE_GREEN_MANA,
        chosen_permanent: Some(NEGATIVE_ID),
        paying_for: None,
    });
    assert!(is_illegal(apply_action(&mut state, ALICE, &action, false)));
    assert!(state.battlefield.contains(&food));
    assert!(!state.objects[&goose].tapped);
}

#[test]
fn activate_mana_ability_sends_the_object_the_mana_is_for() {
    let mut state = main_phase_game();
    let goose = add_object(
        &mut state,
        ALICE,
        card_by_name(GILDED_GOOSE).unwrap().clone(),
    );
    let older = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    let newer = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    state.battlefield.extend([goose, older, newer]);

    let action = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: goose as i64,
        ability_index: GOOSE_GREEN_MANA,
        chosen_permanent: None,
        paying_for: Some(older as i64),
    });
    apply_action(&mut state, ALICE, &action, false).unwrap();

    assert!(state.battlefield.contains(&older));
    assert!(!state.battlefield.contains(&newer));
}

#[test]
fn a_negative_paying_for_is_rejected() {
    let mut state = main_phase_game();
    let goose = add_object(
        &mut state,
        ALICE,
        card_by_name(GILDED_GOOSE).unwrap().clone(),
    );
    let food = add_object(&mut state, ALICE, CardDefinition::from(tokens::food()));
    state.battlefield.extend([goose, food]);

    let action = ActionInput::ActivateManaAbility(ActivateManaAbilityAction {
        object_id: goose as i64,
        ability_index: GOOSE_GREEN_MANA,
        chosen_permanent: None,
        paying_for: Some(NEGATIVE_ID),
    });
    assert!(is_illegal(apply_action(&mut state, ALICE, &action, false)));
    assert!(state.battlefield.contains(&food));
    assert!(!state.objects[&goose].tapped);
}

#[test]
fn negative_target_id_is_rejected_and_the_spell_stays_in_hand() {
    let mut state = main_phase_game();
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    state.add_mana(ALICE, ManaType::Red, 1);
    let target = SpellTarget::Object(ObjectTarget {
        object_id: NEGATIVE_ID,
    });

    let result = apply_action(&mut state, ALICE, &bolt_at(bolt, target), false);

    assert!(is_illegal(result));
    assert!(state.is_in_hand(ALICE, bolt));
}

#[test]
fn cast_spell_passes_priority_unless_the_caster_holds_it() {
    let mut held = main_phase_game();
    let bolt = add_to_hand(&mut held, "Lightning Bolt", ALICE);
    held.add_mana(ALICE, ManaType::Red, 1);
    let mut passed = held.clone();

    apply_action(&mut held, ALICE, &bolt_at(bolt, bob_target()), true).unwrap();
    apply_action(&mut passed, ALICE, &bolt_at(bolt, bob_target()), false).unwrap();

    assert!(held.has_priority(ALICE));
    assert!(passed.has_priority(BOB));
    assert!(!held.stack.is_empty());
    assert!(!passed.stack.is_empty());
}

#[test]
fn spell_resolves_after_both_players_pass() {
    let mut state = main_phase_game();
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    state.add_mana(ALICE, ManaType::Red, 1);
    let pass = ActionInput::PassPriority(PassPriorityAction {});

    apply_action(&mut state, ALICE, &bolt_at(bolt, bob_target()), false).unwrap();
    apply_action(&mut state, BOB, &pass, false).unwrap();

    assert!(state.stack.is_empty());
    assert_eq!(
        state.get_player(BOB).unwrap().life_total,
        STARTING_LIFE - BOLT_DAMAGE
    );
}

#[test]
fn concede_ends_a_two_player_game() {
    let mut state = main_phase_game();
    let action = ActionInput::Concede(ConcedeAction {});

    apply_action(&mut state, BOB, &action, false).unwrap();

    assert_eq!(state.status, GameStatus::Finished);
}

#[test]
fn engine_errors_come_back_unchanged() {
    let mut state = main_phase_game();
    let pass = ActionInput::PassPriority(PassPriorityAction {});

    let result = apply_action(&mut state, BOB, &pass, false);

    assert!(result.is_err());
    assert!(state.has_priority(ALICE));
}
