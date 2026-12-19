use super::activate_mana_ability;
use super::combat::NO_PRIORITY;
use super::legality::{ALREADY_TAPPED, NOT_YOUR_PERMANENT, SUMMONING_SICK};
use super::tests_support::{
    assert_illegal, assert_unimplemented, creature, in_hand, land, main_phase_game, on_battlefield,
    ALICE, BOB,
};
use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::mana::ManaType;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const FIRST_ABILITY: usize = 0;
const STARTING_LIFE: i32 = 20;
const DISCARDED_CARDS: u32 = 1;

fn with_ability(mut definition: CardDefinition, ability: ActivatedAbility) -> CardDefinition {
    definition
        .abilities
        .activated
        .insert(ZoneType::Battlefield, vec![ability]);
    definition
}

fn red_source(state: &mut GameState, owner: &str) -> ObjectId {
    let definition = with_ability(land(), ActivatedAbility::tap_for(ManaType::Red));
    on_battlefield(state, owner, definition)
}

fn red_mana(state: &GameState, player_id: &str) -> u32 {
    state
        .get_player(player_id)
        .unwrap()
        .mana_pool
        .available(ManaType::Red)
}

#[test]
fn a_mana_ability_taps_its_source_and_adds_mana() {
    let mut state = main_phase_game();
    let source = red_source(&mut state, ALICE);

    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();

    assert!(state.objects[&source].tapped);
    assert_eq!(red_mana(&state, ALICE), 1);
}

#[test]
fn a_mana_ability_needs_priority() {
    let mut state = main_phase_game();
    let source = red_source(&mut state, BOB);

    assert_illegal(
        activate_mana_ability(&mut state, BOB, source, FIRST_ABILITY),
        NO_PRIORITY,
    );
    assert_eq!(red_mana(&state, BOB), 0);
}

#[test]
fn a_tapped_source_cannot_pay_a_tap_cost() {
    let mut state = main_phase_game();
    let source = red_source(&mut state, ALICE);
    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        ALREADY_TAPPED,
    );
    assert_eq!(red_mana(&state, ALICE), 1);
}

#[test]
fn a_creature_with_summoning_sickness_cannot_pay_a_tap_cost() {
    let mut state = main_phase_game();
    let definition = with_ability(creature(1, 1), ActivatedAbility::tap_for(ManaType::Red));
    let source = on_battlefield(&mut state, ALICE, definition);
    state.objects.get_mut(&source).unwrap().summoning_sick = true;

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        SUMMONING_SICK,
    );
}

#[test]
fn a_player_cannot_use_a_permanent_of_another_player() {
    let mut state = main_phase_game();
    let source = red_source(&mut state, BOB);

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        NOT_YOUR_PERMANENT,
    );
}

#[test]
fn a_mana_ability_pays_a_sacrifice_cost() {
    let mut state = main_phase_game();
    let mut ability = ActivatedAbility::tap_for(ManaType::Red);
    ability.costs.push(AbilityCost::SacrificeSelf);
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), ability));

    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();

    assert!(state.objects[&source].tapped);
    assert!(state.player_zones[ALICE].graveyard.contains(&source));
    assert_eq!(red_mana(&state, ALICE), 1);
}

#[test]
fn no_cost_is_paid_when_one_cost_cannot_be_paid() {
    let mut state = main_phase_game();
    let mut ability = ActivatedAbility::tap_for(ManaType::Red);
    ability.costs.push(AbilityCost::Discard(DISCARDED_CARDS));
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), ability));
    in_hand(&mut state, ALICE, land());

    assert_unimplemented(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        &format!("the cost Discard({DISCARDED_CARDS})"),
    );
    assert!(!state.objects[&source].tapped);
    assert_eq!(red_mana(&state, ALICE), 0);
}

#[test]
fn a_life_cost_is_a_loss_of_life() {
    let mut state = main_phase_game();
    let mut ability = ActivatedAbility::tap_for(ManaType::Red);
    ability.costs.push(AbilityCost::PayLife(1));
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), ability));

    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE - 1
    );
    assert_eq!(red_mana(&state, ALICE), 1);
}

#[test]
fn a_mana_ability_with_another_effect_pays_nothing() {
    let mut state = main_phase_game();
    let ability = ActivatedAbility {
        costs: vec![AbilityCost::TapSelf],
        effect: AbilityEffect::Effect(Box::new(Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        })),
        is_mana_ability: true,
        activate_only_as_sorcery: false,
        target_optional: false,
        condition: None,
        special_action: false,
    };
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), ability));

    assert_unimplemented(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        "a mana ability that does not add mana",
    );
    assert!(!state.objects[&source].tapped);
}
