use std::collections::HashMap;

use mtg_engine::engine::actions::tests_support::{
    creature, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use mtg_engine::engine::legal_actions::LegalAction;
use mtg_engine::game::card::{CardDefinition, ObjectId};
use mtg_engine::game::continuous::{RuleAbility, SpellFilter};
use mtg_engine::game::effect::ControllerFilter;
use mtg_engine::game::mana::ManaCost;
use mtg_engine::game::state::tests_helper::add_object;
use mtg_engine::game::state::GameState;
use mtg_engine::game::zone::ZoneType;

use super::legal_action_info_for;

const TRAINER: &str = "Thundertrap Trainer";
const ISLAND: &str = "Island";
/// {2}{U} and offspring {4}.
const ISLANDS_FOR_THE_TAXED_TOTAL: usize = 7;
const TAX: u32 = 1;
const TEST_POWER: i32 = 1;
const TRAINER_WITH_OFFSPRING: [&str; 3] = ["{1}", "{U}", "{4}"];
const TAXED_TRAINER_WITH_OFFSPRING: [&str; 3] = ["{2}", "{U}", "{4}"];

/// "Spells your opponents cast cost {1} more to cast."
fn opponents_pay_more() -> CardDefinition {
    let rule = RuleAbility::SpellsCostMore {
        spells: SpellFilter {
            controller: ControllerFilter::Opponent,
            ..SpellFilter::any()
        },
        amount: TAX,
    };
    let mut definition = creature(TEST_POWER, TEST_POWER);
    definition.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![rule.into()])]);
    definition
}

/// Bob controls the cost change, and his Thundertrap Trainer is in exile.
/// Each player has the Islands to pay the taxed total with offspring, since
/// only a payable optional cost is listed.
fn bobs_exiled_trainer() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    for player in [ALICE, BOB] {
        for _ in 0..ISLANDS_FOR_THE_TAXED_TOTAL {
            on_battlefield(&mut state, player, registered(ISLAND));
        }
    }
    on_battlefield(&mut state, BOB, opponents_pay_more());
    let trainer = add_object(&mut state, BOB, registered(TRAINER));
    state.exile.insert(trainer);
    (state, trainer)
}

fn total_with_offspring(state: &GameState, object_id: ObjectId, caster: &str) -> Vec<String> {
    let action = LegalAction::CastSpell {
        object_id,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: ManaCost { symbols: vec![] },
        targeted_cost: None,
        bestow_target: None,
        alternative_costs: vec![],
    };
    legal_action_info_for(action, state, caster)
        .optional_costs
        .unwrap()
        .remove(0)
        .total_mana_cost
}

// CR 601.2f: a cost change that applies to one player changes the total of
// the player who casts the card, whoever the owner is (CR 108.3).
#[test]
fn a_one_sided_cost_change_applies_to_the_caster_of_an_opponents_card() {
    let (state, trainer) = bobs_exiled_trainer();

    assert_eq!(
        total_with_offspring(&state, trainer, ALICE),
        TAXED_TRAINER_WITH_OFFSPRING
    );
}

#[test]
fn a_one_sided_cost_change_leaves_the_total_of_its_controller() {
    let (state, trainer) = bobs_exiled_trainer();

    assert_eq!(
        total_with_offspring(&state, trainer, BOB),
        TRAINER_WITH_OFFSPRING
    );
}
