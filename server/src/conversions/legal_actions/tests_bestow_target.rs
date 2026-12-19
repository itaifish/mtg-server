use mtg_engine::engine::actions::tests_support::{
    creature, main_phase_game, on_battlefield, ALICE,
};
use mtg_engine::engine::legal_actions::{LegalAction, TargetRequirement};
use mtg_engine::game::effect::TargetKind;
use mtg_engine::game::mana::ManaCost;
use mtg_engine::game::stack::SpellTarget;
use mtg_server_sdk::model as api;

use super::legal_action_info;
use super::tests_targeted_cost::card;

const BESTOW_CARD: &str = "Detective's Phoenix";

// CR 702.103a
#[test]
fn a_cast_action_sends_the_target_of_the_bestowed_spell() {
    let mut state = main_phase_game();
    let phoenix = card(&mut state, ALICE, BESTOW_CARD);
    let bears = on_battlefield(&mut state, ALICE, creature(2, 2));
    let action = LegalAction::CastSpell {
        object_id: phoenix,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: Some(TargetRequirement {
            kinds: vec![TargetKind::Creature],
            legal_targets: vec![SpellTarget::Object(bears)],
            relation: None,
        }),
        alternative_costs: vec![],
    };

    let info = legal_action_info(action, &state);

    assert_eq!(info.target_requirements, Some(vec![]));
    assert_eq!(
        info.bestow_target,
        Some(api::TargetRequirement {
            valid_kinds: vec![api::TargetKind::Creature],
            legal_targets: vec![api::SpellTarget::Object(api::ObjectTarget {
                object_id: bears as i64,
            })],
            relation: None,
        })
    );
}

#[test]
fn a_cast_action_without_bestow_sends_no_bestow_target() {
    let mut state = main_phase_game();
    let bolt = card(&mut state, ALICE, "Lightning Bolt");
    let action = LegalAction::CastSpell {
        object_id: bolt,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs: vec![],
    };

    assert_eq!(legal_action_info(action, &state).bestow_target, None);
}
