use mtg_engine::cards::card_by_name;
use mtg_engine::engine::actions::tests_support::{in_hand, main_phase_game, ALICE, BOB};
use mtg_engine::engine::actions::{cast_spell_with, pass_priority};
use mtg_engine::engine::legal_actions::for_player;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::legal_action_info;

pub(super) const DISPUTE: &str = "Mystical Dispute";

pub(super) fn card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    in_hand(state, owner, card_by_name(name).unwrap().clone())
}

/// Alice casts the spell from her mana pool and keeps priority.
pub(super) fn alice_casts(state: &mut GameState, name: &str, mana: ManaType) -> ObjectId {
    let spell = card(state, ALICE, name);
    state.get_player_mut(ALICE).unwrap().mana_pool.add(mana, 1);
    let request = CastRequest {
        object_id: spell,
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
    spell
}

/// Bob's cast action for the object, as the API sends it.
pub(super) fn cast_action(state: &GameState, object_id: ObjectId) -> api::LegalAction {
    for_player(state, BOB)
        .into_iter()
        .map(|action| legal_action_info(action, state))
        .find(|action| {
            action.action_type == api::LegalActionType::CastSpell
                && action.object_id == Some(object_id as i64)
        })
        .unwrap()
}

pub(super) fn strings(symbols: &[&str]) -> Option<Vec<String>> {
    Some(symbols.iter().map(ToString::to_string).collect())
}

#[test]
fn a_cost_that_every_target_lowers_is_sent_as_the_cost() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    alice_casts(&mut state, "Preordain", ManaType::Blue);
    pass_priority(&mut state, ALICE).unwrap();

    let action = cast_action(&state, dispute);

    assert_eq!(action.mana_cost, strings(&["{U}"]));
    assert_eq!(action.description, None);
}

#[test]
fn a_cost_that_some_targets_lower_is_sent_with_its_condition() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    alice_casts(&mut state, "Preordain", ManaType::Blue);
    alice_casts(&mut state, "Silence", ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();

    let action = cast_action(&state, dispute);

    assert_eq!(action.mana_cost, strings(&["{2}", "{U}"]));
    assert_eq!(
        action.description.as_deref(),
        Some("Costs {U} with one of these targets: Preordain.")
    );
}

#[test]
fn a_spell_with_one_cost_has_no_description() {
    let mut state = main_phase_game();
    let bolt = card(&mut state, BOB, "Lightning Bolt");
    state.priority_index = 1;

    let action = cast_action(&state, bolt);

    assert_eq!(action.mana_cost, strings(&["{R}"]));
    assert_eq!(action.description, None);
}
