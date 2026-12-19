use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::mana::{Color, ManaCost, ManaSymbol};
use mtg_engine::game::phases_and_steps::Phase;
use mtg_engine::game::state::tests_helper::{add_to_hand, two_player_game};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::legal_action_info;
use super::tests_support::{add_land_with_unpayable_first_ability, add_permanent, ALICE};

const SECOND_ABILITY_INDEX: i32 = 1;

fn api_actions(state: &GameState, player_id: &str) -> Vec<api::LegalAction> {
    for_player(state, player_id)
        .into_iter()
        .map(|action| legal_action_info(action, state))
        .collect()
}

fn of_type(
    actions: &[api::LegalAction],
    action_type: api::LegalActionType,
) -> Vec<&api::LegalAction> {
    actions
        .iter()
        .filter(|action| action.action_type == action_type)
        .collect()
}

#[test]
fn ability_index_skips_abilities_that_are_not_legal() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let land = add_land_with_unpayable_first_ability(&mut state, ALICE);
    state.get_player_mut(ALICE).unwrap().life_total = 0;

    let actions = api_actions(&state, ALICE);

    let mana_abilities = of_type(&actions, api::LegalActionType::ActivateManaAbility);
    assert_eq!(mana_abilities.len(), 1);
    assert_eq!(mana_abilities[0].object_id, Some(land as i64));
    assert_eq!(mana_abilities[0].ability_index, Some(SECOND_ABILITY_INDEX));
    let produced = mana_abilities[0].mana_produced.as_ref().unwrap();
    assert_eq!(produced.red.unrestricted, 1);
    assert_eq!(produced.black.unrestricted, 0);
}

#[test]
fn single_mana_ability_has_index_zero() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    add_permanent(&mut state, ALICE, "Forest");

    let actions = api_actions(&state, ALICE);

    let mana_abilities = of_type(&actions, api::LegalActionType::ActivateManaAbility);
    assert_eq!(mana_abilities.len(), 1);
    assert_eq!(mana_abilities[0].ability_index, Some(0));
}

#[test]
fn only_mana_abilities_carry_an_ability_index() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    add_to_hand(&mut state, "Forest", ALICE);
    add_to_hand(&mut state, "Lightning Bolt", ALICE);

    let actions = api_actions(&state, ALICE);

    assert!(!actions.is_empty());
    assert!(actions.iter().all(|action| action.ability_index.is_none()));
}

#[test]
fn cast_spell_sends_the_cost_in_cr_notation() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    let bears = add_to_hand(&mut state, "Grizzly Bears", ALICE);

    let actions = api_actions(&state, ALICE);

    let casts = of_type(&actions, api::LegalActionType::CastSpell);
    let cost_of = |object_id: u64| {
        casts
            .iter()
            .find(|action| action.object_id == Some(object_id as i64))
            .and_then(|action| action.mana_cost.clone())
    };
    assert_eq!(cost_of(bolt), Some(vec!["{R}".to_string()]));
    assert_eq!(
        cost_of(bears),
        Some(vec!["{1}".to_string(), "{G}".to_string()])
    );
}

#[test]
fn cast_spell_cost_is_the_total_cost_of_the_action_and_not_the_printed_cost() {
    let mut state = two_player_game();
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    let action = LegalAction::CastSpell {
        object_id: bolt,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost {
            symbols: vec![ManaSymbol::Generic(2), ManaSymbol::Colored(Color::Red)],
        },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs: vec![],
    };

    let info = legal_action_info(action, &state);

    assert_eq!(
        info.mana_cost,
        Some(vec!["{2}".to_string(), "{R}".to_string()])
    );
}

#[test]
fn cast_spell_keeps_its_target_requirements() {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    add_to_hand(&mut state, "Lightning Bolt", ALICE);

    let actions = api_actions(&state, ALICE);

    let casts = of_type(&actions, api::LegalActionType::CastSpell);
    let requirements = casts[0].target_requirements.as_ref().unwrap();
    assert_eq!(requirements.len(), 1);
    assert!(requirements[0]
        .valid_kinds
        .contains(&api::TargetKind::Player));
    assert!(requirements[0]
        .valid_kinds
        .contains(&api::TargetKind::Creature));
}
