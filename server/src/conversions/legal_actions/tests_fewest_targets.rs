use mtg_engine::engine::actions::tests_support::main_phase_game;
use mtg_engine::engine::legal_actions::LegalAction;
use mtg_engine::game::mana::ManaCost;

use super::legal_action_info;

const OBJECT: u64 = 1;
const ABILITY_INDEX: usize = 1;
const FEWEST: usize = 1;

fn ability(fewest_targets: Option<usize>) -> LegalAction {
    LegalAction::ActivateAbility {
        object_id: OBJECT,
        ability_index: ABILITY_INDEX,
        target_requirements: vec![],
        fewest_targets,
        mana_cost_symbols: vec![],
        costs: vec![],
        description: String::new(),
    }
}

fn spell(fewest_targets: Option<usize>) -> LegalAction {
    LegalAction::CastSpell {
        object_id: OBJECT,
        target_requirements: vec![],
        fewest_targets,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs: vec![],
    }
}

// CR 601.2c
#[test]
fn an_ability_sends_the_fewest_targets_it_takes() {
    let info = legal_action_info(ability(Some(FEWEST)), &main_phase_game());

    assert_eq!(info.fewest_targets, Some(FEWEST as i32));
}

#[test]
fn a_spell_sends_the_fewest_targets_it_takes() {
    let info = legal_action_info(spell(Some(FEWEST)), &main_phase_game());

    assert_eq!(info.fewest_targets, Some(FEWEST as i32));
}

#[test]
fn an_action_that_needs_every_target_sends_no_fewest() {
    let state = main_phase_game();

    assert_eq!(
        legal_action_info(ability(None), &state).fewest_targets,
        None
    );
    assert_eq!(legal_action_info(spell(None), &state).fewest_targets, None);
}
