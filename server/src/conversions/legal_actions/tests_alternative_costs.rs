use mtg_engine::engine::actions::tests_support::{main_phase_game, ALICE};
use mtg_engine::engine::legal_actions::{AlternativeWayCost, LegalAction};
use mtg_engine::game::casting::AlternativeCostKind;
use mtg_engine::game::mana::{Color, ManaCost, ManaSymbol};
use mtg_server_sdk::model as api;

use super::legal_action_info;
use super::tests_targeted_cost::card;

const BESTOW_CARD: &str = "Detective's Phoenix";

fn cast_with(alternative_costs: Vec<AlternativeWayCost>) -> api::LegalAction {
    let mut state = main_phase_game();
    let phoenix = card(&mut state, ALICE, BESTOW_CARD);
    let action = LegalAction::CastSpell {
        object_id: phoenix,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs,
    };
    legal_action_info(action, &state)
}

// CR 702.103a
#[test]
fn a_cast_action_sends_each_alternative_cost_with_its_way() {
    let bestow = ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Red)],
    };
    let info = cast_with(vec![AlternativeWayCost {
        kind: AlternativeCostKind::Bestow,
        mana_cost: bestow,
        description: None,
    }]);

    assert_eq!(
        info.alternative_costs,
        Some(vec![api::AlternativeCost {
            cast_way: api::CastWayEnum::Bestow,
            mana_cost: vec!["{R}".to_string()],
            description: None,
        }])
    );
}

// CR 118.9: a cost exiled from the hand has no mana.
#[test]
fn an_alternative_cost_with_no_mana_sends_an_empty_cost() {
    let info = cast_with(vec![AlternativeWayCost {
        kind: AlternativeCostKind::Pitch,
        mana_cost: ManaCost { symbols: vec![] },
        description: None,
    }]);

    assert_eq!(
        info.alternative_costs,
        Some(vec![api::AlternativeCost {
            cast_way: api::CastWayEnum::Pitch,
            mana_cost: vec![],
            description: None,
        }])
    );
}

#[test]
fn a_cast_action_with_no_alternative_cost_sends_none() {
    assert_eq!(cast_with(vec![]).alternative_costs, None);
}

// CR 702.66b: delve is not an alternative cost, and the API has no way for it.
#[test]
fn a_kind_the_api_has_no_way_for_is_left_out() {
    let info = cast_with(vec![AlternativeWayCost {
        kind: AlternativeCostKind::Delve,
        mana_cost: ManaCost { symbols: vec![] },
        description: None,
    }]);

    assert_eq!(info.alternative_costs, None);
}
