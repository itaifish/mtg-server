use super::{for_player, LegalAction};
use crate::cards::card_by_name;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::mana::{ManaCost, ManaSymbol, ManaType};
use crate::game::phases_and_steps::Phase;
use crate::game::state::tests_helper::{add_object, add_to_hand, two_player_game};
use crate::game::state::GameState;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn main_phase() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    state
}

fn permanent(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = add_object(state, owner, card_by_name(name).unwrap().clone());
    state.battlefield.insert(id);
    id
}

fn cast_actions(state: &GameState, player_id: &str) -> Vec<(ObjectId, Vec<String>, usize)> {
    for_player(state, player_id)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                mana_cost,
                ..
            } => Some((
                object_id,
                mana_cost.symbol_strings(),
                target_requirements.len(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn a_card_with_escape_is_offered_from_the_graveyard_for_its_escape_cost() {
    let mut state = main_phase();
    let escape_cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(2)],
    };
    let definition = CardDefinition {
        casting: CastingRules {
            alternative_costs: vec![AlternativeCost::escape(escape_cost, 1)],
            ..Default::default()
        },
        ..card_by_name("Grizzly Bears").unwrap().clone()
    };
    let other = add_object(&mut state, ALICE, CardDefinition::default());
    let card = add_object(&mut state, ALICE, definition);
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .extend([other, card]);

    assert_eq!(
        cast_actions(&state, ALICE),
        [(card, vec!["{2}".to_string()], 0)]
    );
}

#[test]
fn a_card_in_exile_is_offered_to_the_player_who_may_cast_it() {
    let mut state = main_phase();
    let bolt = add_object(
        &mut state,
        BOB,
        card_by_name("Lightning Bolt").unwrap().clone(),
    );
    state.exile.insert(bolt);
    assert!(cast_actions(&state, ALICE).is_empty());

    state.add_rule_effect(
        RuleEffectKind::MayCast {
            object: state.object_epoch(bolt).unwrap(),
            player: ALICE.into(),
        },
        Duration::UntilEndOfTurn,
    );

    assert_eq!(
        cast_actions(&state, ALICE),
        [(bolt, vec!["{R}".to_string()], 1)]
    );
}

#[test]
fn a_modal_spell_is_offered_without_target_requirements() {
    let mut state = main_phase();
    let charm = add_to_hand(&mut state, "Thraben Charm", ALICE);

    assert_eq!(
        cast_actions(&state, ALICE),
        [(charm, vec!["{1}".to_string(), "{W}".to_string()], 0)]
    );
}

#[test]
fn a_spell_that_an_effect_forbids_is_not_offered() {
    let mut state = main_phase();
    add_to_hand(&mut state, "Lightning Bolt", ALICE);
    assert_eq!(cast_actions(&state, ALICE).len(), 1);

    state.add_rule_effect(
        RuleEffectKind::PlayerCantCastSpells(ALICE.into()),
        Duration::UntilEndOfTurn,
    );

    assert!(cast_actions(&state, ALICE).is_empty());
}

#[test]
fn a_nonbasic_land_under_blood_moon_is_offered_for_red_mana_only() {
    let mut state = main_phase();
    let foundry = permanent(&mut state, ALICE, "Sacred Foundry");
    permanent(&mut state, BOB, "Blood Moon");

    let mana: Vec<(usize, ManaType)> = for_player(&state, ALICE)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced,
                ..
            } if object_id == foundry => Some((ability_index, mana_produced[0].mana_type)),
            _ => None,
        })
        .collect();

    assert_eq!(mana, [(0, ManaType::Red)]);
}
