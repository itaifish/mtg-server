use std::collections::HashMap;

use super::ability_cost::{pay_fixed_costs, MANA_PAYMENT_REQUIRED};
use super::activate::{activate_ability, NOT_AN_ACTIVATED_ABILITY};
use super::legality::SUMMONING_SICK;
use super::tests_support::{
    assert_illegal, assert_unimplemented, creature, land, main_phase_game, on_battlefield, ALICE,
};
use super::ActionError;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::{AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::{Effect, Filter, PlayerSpec, Value};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType};
use crate::game::state::{DecisionKind, GameState};
use crate::game::zone::ZoneType;

const FIRST_ABILITY: usize = 0;
const CREATURE: &str = "Creature";
const LAND_NAME: &str = "Test Land";

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(1),
        player: PlayerSpec::Controller,
    }
}

fn with_ability(mut definition: CardDefinition, costs: Vec<AbilityCost>) -> CardDefinition {
    definition.abilities.activated = HashMap::from([(
        ZoneType::Battlefield,
        vec![ActivatedAbility::on_stack(costs, gain_life())],
    )]);
    definition
}

fn until_end_of_turn(
    state: &mut GameState,
    object_id: ObjectId,
    layer: Layer,
    modification: Modification,
) {
    state.add_continuous_effect(ContinuousEffect::new(
        object_id,
        layer,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(object_id),
        modification,
    ));
}

fn activate(state: &mut GameState, source: ObjectId) -> Result<(), ActionError> {
    activate_ability(state, ALICE, source, FIRST_ABILITY, vec![], &[])
}

fn offers_an_ability(state: &GameState) -> bool {
    for_player(state, ALICE)
        .iter()
        .any(|action| matches!(action, LegalAction::ActivateAbility { .. }))
}

#[test]
fn a_permanent_that_lost_its_abilities_cannot_activate_them() {
    let mut state = main_phase_game();
    let definition = with_ability(creature(1, 1), vec![AbilityCost::TapSelf]);
    let source = on_battlefield(&mut state, ALICE, definition);
    assert!(offers_an_ability(&state));

    until_end_of_turn(
        &mut state,
        source,
        Layer::Ability,
        Modification::RemoveAbilities,
    );

    // CR 613.1f
    assert!(!offers_an_ability(&state));
    assert_illegal(activate(&mut state, source), NOT_AN_ACTIVATED_ABILITY);
}

#[test]
fn haste_from_an_effect_lets_a_new_creature_pay_a_tap_cost() {
    let mut state = main_phase_game();
    let definition = with_ability(creature(1, 1), vec![AbilityCost::TapSelf]);
    let source = on_battlefield(&mut state, ALICE, definition);
    state.objects.get_mut(&source).unwrap().summoning_sick = true;
    assert_illegal(activate(&mut state, source), SUMMONING_SICK);

    until_end_of_turn(
        &mut state,
        source,
        Layer::Ability,
        Modification::AddKeyword(Keyword::Haste),
    );

    // CR 702.10c
    activate(&mut state, source).unwrap();
    assert!(state.objects[&source].tapped);
}

#[test]
fn an_exert_cost_of_an_ability_on_the_stack_keeps_the_permanent_tapped() {
    let mut state = main_phase_game();
    let costs = vec![AbilityCost::TapSelf, AbilityCost::ExertSelf];
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), costs));

    activate(&mut state, source).unwrap();
    assert!(state.is_exerted(source));
    state.advance_turn();
    state.advance_turn();

    // CR 701.43a
    assert!(state.objects[&source].tapped);
    assert!(!state.is_exerted(source));
}

#[test]
fn a_sacrifice_cost_reads_the_types_that_continuous_effects_give() {
    let mut state = main_phase_game();
    let costs = vec![AbilityCost::Sacrifice {
        count: 1,
        filters: vec![Filter::HasType(CREATURE.into())],
    }];
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), costs));
    assert!(!offers_an_ability(&state));

    let animated = on_battlefield(&mut state, ALICE, land());
    until_end_of_turn(
        &mut state,
        animated,
        Layer::Type,
        Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
        },
    );

    // CR 613.1d
    activate(&mut state, source).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(
        decision.kind,
        DecisionKind::ChooseMode {
            min: 1,
            max: 1,
            options: vec![LAND_NAME.into()],
        }
    );
}

#[test]
fn no_cost_is_paid_when_the_mana_payment_is_missing() {
    let mut state = main_phase_game();
    let generic = ManaCost {
        symbols: vec![ManaSymbol::Generic(1)],
    };
    let costs = vec![AbilityCost::TapSelf, AbilityCost::Mana(generic)];
    let source = on_battlefield(&mut state, ALICE, with_ability(land(), costs));
    state.add_mana(ALICE, ManaType::Red, 1);

    assert_illegal(activate(&mut state, source), MANA_PAYMENT_REQUIRED);

    assert!(!state.objects[&source].tapped);
    assert!(state.stack.is_empty());
}

#[test]
fn a_cost_that_needs_a_choice_is_not_a_fixed_cost() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    on_battlefield(&mut state, ALICE, creature(1, 1));
    let costs = [
        AbilityCost::TapSelf,
        AbilityCost::Sacrifice {
            count: 1,
            filters: vec![],
        },
    ];

    assert_unimplemented(
        pay_fixed_costs(&mut state, ALICE, source, &costs),
        "the cost Sacrifice { count: 1, filters: [] }",
    );
    assert!(!state.objects[&source].tapped);
}
