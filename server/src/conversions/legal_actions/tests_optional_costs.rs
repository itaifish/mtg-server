use mtg_engine::engine::actions::tests_support::{in_hand, main_phase_game, registered, ALICE};
use mtg_engine::engine::legal_actions::LegalAction;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::mana::{ManaCost, ManaType};
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::legal_action_info;

const TRAINER: &str = "Thundertrap Trainer";
const BEARS: &str = "Grizzly Bears";
const OFFSPRING_LABEL: &str = "Offspring";
/// {1}{U} and offspring {4}.
const MANA_WITH_OFFSPRING: u32 = 6;

fn cast_action(state: &GameState, object_id: ObjectId) -> api::LegalAction {
    let action = LegalAction::CastSpell {
        object_id,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs: vec![],
    };
    legal_action_info(action, state)
}

fn symbols(texts: &[&str]) -> Vec<String> {
    texts.iter().map(ToString::to_string).collect()
}

// CR 601.2b, 702.175a: the cast lists offspring with its mana and the total
// cost with it, so a client can announce it before paying.
#[test]
fn a_cast_action_lists_each_optional_additional_cost() {
    let mut state = main_phase_game();
    let trainer = in_hand(&mut state, ALICE, registered(TRAINER));
    let pool = &mut state.get_player_mut(ALICE).unwrap().mana_pool;
    pool.add(ManaType::Blue, MANA_WITH_OFFSPRING);

    let info = cast_action(&state, trainer);

    assert_eq!(
        info.optional_costs,
        Some(vec![api::OptionalCost {
            index: 0,
            label: OFFSPRING_LABEL.to_string(),
            mana_cost: symbols(&["{4}"]),
            total_mana_cost: symbols(&["{1}", "{U}", "{4}"]),
        }])
    );
}

#[test]
fn a_card_with_no_optional_cost_lists_none() {
    let mut state = main_phase_game();
    let bears = in_hand(&mut state, ALICE, registered(BEARS));

    assert_eq!(cast_action(&state, bears).optional_costs, None);
}
