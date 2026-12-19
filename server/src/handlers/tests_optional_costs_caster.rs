use mtg_engine::engine::actions::cast_spell;
use mtg_engine::engine::actions::combat::{declare_attackers, declare_blockers};
use mtg_engine::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE, BOB,
};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::phases_and_steps::{CombatStep, Phase};
use mtg_engine::game::state::tests_helper::stack_library;
use mtg_engine::game::state::{AttackTarget, AttackerInfo, GameState};
use mtg_server_sdk::model as api;

use super::legal_actions_view;

const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const SPHERE: &str = "Damping Sphere";
const TRAINER: &str = "Thundertrap Trainer";
const BAUBLE: &str = "Mishra's Bauble";
const PLAINS: &str = "Plains";
const ISLAND: &str = "Island";
/// {2}{U} and offspring {4}.
const ISLANDS_FOR_THE_TAXED_TOTAL: usize = 7;
const OFFSPRING_LABEL: &str = "Offspring";
const OFFSPRING_COST: &str = "{4}";
const TRAINER_WITH_OFFSPRING: [&str; 3] = ["{1}", "{U}", "{4}"];
const TAXED_TRAINER_WITH_OFFSPRING: [&str; 3] = ["{2}", "{U}", "{4}"];

/// Alice's Ragavan deals combat damage to Bob and exiles the top card of
/// his library. Returns that card, with Alice in her second main phase.
fn ragavan_exiles_bobs_top_card(state: &mut GameState, top: &str) -> ObjectId {
    let exiled = stack_library(state, BOB, &[top, PLAINS])[0];
    let ragavan = on_battlefield(state, ALICE, registered(RAGAVAN));
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attack = AttackerInfo {
        object_id: ragavan,
        target: AttackTarget::Player(BOB.into()),
    };
    declare_attackers(state, ALICE, vec![attack]).unwrap();
    pass_all(state).unwrap();
    declare_blockers(state, BOB, vec![]).unwrap();
    while state.phase != Phase::PostcombatMain {
        pass_all(state).unwrap();
    }
    assert!(state.exile.contains(&exiled));
    exiled
}

/// Only a payable optional cost is listed, so Alice gets the Islands for the
/// taxed total with offspring.
fn give_alice_islands(state: &mut GameState) {
    for _ in 0..ISLANDS_FOR_THE_TAXED_TOTAL {
        on_battlefield(state, ALICE, registered(ISLAND));
    }
}

fn optional_costs(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
) -> Vec<api::OptionalCost> {
    legal_actions_view(state, player_id, None)
        .actions
        .into_iter()
        .find(|action| {
            action.action_type == api::LegalActionType::CastSpell
                && action.object_id == Some(object_id as i64)
        })
        .unwrap_or_else(|| panic!("{player_id} has no cast action for object {object_id}"))
        .optional_costs
        .unwrap_or_default()
}

fn symbols(texts: &[&str]) -> Vec<String> {
    texts.iter().map(ToString::to_string).collect()
}

// CR 601.2f, 108.3: the total cost is the cost for the player who casts the
// spell, who is not the owner of a card that Ragavan exiled. Damping Sphere
// adds {1} for the spell Alice cast this turn and nothing for Bob.
#[test]
fn the_total_with_an_optional_cost_is_the_total_for_the_caster() {
    let mut state = main_phase_game();
    give_alice_islands(&mut state);
    on_battlefield(&mut state, BOB, registered(SPHERE));
    let bauble = in_hand(&mut state, ALICE, registered(BAUBLE));
    cast_spell(&mut state, ALICE, bauble, &[], vec![]).unwrap();
    pass_all(&mut state).unwrap();
    let trainer = ragavan_exiles_bobs_top_card(&mut state, TRAINER);

    let offers = optional_costs(&state, ALICE, trainer);

    assert_eq!(
        offers,
        vec![api::OptionalCost {
            index: 0,
            label: OFFSPRING_LABEL.to_string(),
            mana_cost: symbols(&[OFFSPRING_COST]),
            total_mana_cost: symbols(&TAXED_TRAINER_WITH_OFFSPRING),
        }]
    );
}

// CR 601.2f: with no cost change the caster's total is the printed one.
#[test]
fn the_total_for_an_exiled_card_has_no_tax_without_a_cost_change() {
    let mut state = main_phase_game();
    give_alice_islands(&mut state);
    let trainer = ragavan_exiles_bobs_top_card(&mut state, TRAINER);

    let offers = optional_costs(&state, ALICE, trainer);

    assert_eq!(offers.len(), 1);
    assert_eq!(offers[0].total_mana_cost, symbols(&TRAINER_WITH_OFFSPRING));
}
