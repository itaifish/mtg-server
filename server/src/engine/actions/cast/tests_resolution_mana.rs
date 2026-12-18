//! CR 608.2g, 601.2g: the caster of a spell that is cast while an ability
//! resolves may activate mana abilities for its cost. The engine taps the
//! untapped mana sources for what the pool does not pay.

use std::collections::HashMap;

use super::{advance_cast, INVALID_CASUALTY};
use crate::engine::actions::tests_support::{
    in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with, resolve_choice, ActionError};
use crate::game::ability::{Abilities, AbilityCost, ActivatedAbility, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{CastRequest, CastingRules};
use crate::game::continuous::{RuleAbility, SpellFilter};
use crate::game::effect::ControllerFilter;
use crate::game::mana::{Color, ManaCost, ManaProduction, ManaSymbol, ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const SCEPTER: &str = "Isochron Scepter";
const CHANT: &str = "Orim's Chant";
const PLAINS: &str = "Plains";
const MOUNTAIN: &str = "Mountain";
/// A land that adds {R} or {W}.
const SACRED_FOUNDRY: &str = "Sacred Foundry";
/// "Each spell that would cost less than three mana to cast costs three
/// mana to cast."
const TRINISPHERE: &str = "Trinisphere";
const COST_FLOOR: usize = 3;
const SCEPTER_MANA: u32 = 2;
const SCEPTER_COPY: usize = 0;
const KICKER: u32 = 0;
const FIRST_OPTION: u32 = 0;

fn add_mana(state: &mut GameState, mana_type: ManaType, amount: u32) {
    let pool = &mut state.get_player_mut(ALICE).unwrap().mana_pool;
    pool.add(mana_type, amount);
}

fn white_in_pool(state: &GameState) -> u32 {
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    pool.available(ManaType::White)
}

fn is_tapped(state: &GameState, object_id: ObjectId) -> bool {
    state.objects[&object_id].tapped
}

fn answer(state: &mut GameState, answer: DecisionAnswer) {
    resolve_choice(state, ALICE, answer).unwrap();
}

/// Alice controls Isochron Scepter with Orim's Chant exiled with it.
fn scepter_with_chant() -> (GameState, ObjectId) {
    let mut state = main_phase_game();
    let scepter = in_hand(&mut state, ALICE, registered(SCEPTER));
    in_hand(&mut state, ALICE, registered(CHANT));
    add_mana(&mut state, ManaType::Colorless, SCEPTER_MANA);
    let request = CastRequest {
        object_id: scepter,
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    pass_all(&mut state).unwrap();
    pass_all(&mut state).unwrap();
    answer(&mut state, DecisionAnswer::YesNo(true));
    answer(&mut state, DecisionAnswer::Modes(vec![FIRST_OPTION]));
    (state, scepter)
}

/// Alice activates the Scepter with mana that is spent on it, copies the
/// Chant and targets Bob with the copy.
fn cast_the_copy(state: &mut GameState, scepter: ObjectId) {
    add_mana(state, ManaType::Colorless, SCEPTER_MANA);
    let payment = [SymbolPayment {
        paid_with: vec![ManaType::Colorless; SCEPTER_MANA as usize],
    }];
    activate_ability(state, ALICE, scepter, SCEPTER_COPY, vec![], &payment).unwrap();
    pass_all(state).unwrap();
    answer(state, DecisionAnswer::YesNo(true));
    answer(
        state,
        DecisionAnswer::Objects(vec![SpellTarget::Player(BOB.into())]),
    );
}

fn tax_noncreature_spells(state: &mut GameState) {
    let tax = CardDefinition {
        name: "Test Thalia".into(),
        card_types: vec![CardType::Artifact],
        abilities: Abilities {
            static_abilities: HashMap::from([(
                ZoneType::Battlefield,
                vec![StaticAbility::from(RuleAbility::SpellsCostMore {
                    spells: SpellFilter {
                        controller: ControllerFilter::Any,
                        card_types: vec![],
                        excluded_card_types: vec![CardType::Creature],
                        colors: vec![],
                    },
                    amount: 1,
                })],
            )]),
            ..Default::default()
        },
        ..Default::default()
    };
    on_battlefield(state, BOB, tax);
}

fn kicker_is_offered(state: &GameState) -> bool {
    state
        .pending_decision
        .as_ref()
        .is_some_and(|decision| matches!(decision.kind, DecisionKind::ChooseMode { .. }))
}

fn kick(state: &mut GameState) {
    answer(state, DecisionAnswer::Modes(vec![KICKER]));
}

/// Whether the copy on the stack was kicked.
fn copy_was_kicked(state: &GameState) -> bool {
    let copy = state.stack.entries().last().unwrap().source_id();
    assert!(state.objects[&copy].is_copy);
    state.cast_record(copy).unwrap().was_kicked()
}

#[test]
fn a_copy_cast_in_a_resolution_is_kicked_with_mana_from_an_untapped_land() {
    let (mut state, scepter) = scepter_with_chant();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));

    cast_the_copy(&mut state, scepter);
    assert!(kicker_is_offered(&state));
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert!(is_tapped(&state, plains));
    assert_eq!(white_in_pool(&state), 0);
}

#[test]
fn the_mana_pool_pays_the_kicker_before_a_land_is_tapped() {
    let (mut state, scepter) = scepter_with_chant();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));
    add_mana(&mut state, ManaType::White, 1);

    cast_the_copy(&mut state, scepter);
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert!(!is_tapped(&state, plains));
    assert_eq!(white_in_pool(&state), 0);
}

#[test]
fn a_caster_who_declines_the_kicker_taps_nothing() {
    let (mut state, scepter) = scepter_with_chant();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));

    cast_the_copy(&mut state, scepter);
    answer(&mut state, DecisionAnswer::Modes(vec![]));

    assert!(!copy_was_kicked(&state));
    assert!(!is_tapped(&state, plains));
}

#[test]
fn the_kicker_is_not_offered_when_no_untapped_source_adds_its_mana() {
    let (mut state, scepter) = scepter_with_chant();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));
    state.objects.get_mut(&plains).unwrap().tapped = true;
    let mountain = on_battlefield(&mut state, ALICE, registered(MOUNTAIN));
    on_battlefield(&mut state, BOB, registered(PLAINS));

    cast_the_copy(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(!copy_was_kicked(&state));
    assert!(!is_tapped(&state, mountain));
}

#[test]
fn the_kicker_is_not_offered_when_a_tax_makes_it_unpayable() {
    let (mut state, scepter) = scepter_with_chant();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));
    tax_noncreature_spells(&mut state);

    cast_the_copy(&mut state, scepter);

    assert!(state.pending_decision.is_none());
    assert!(!copy_was_kicked(&state));
    // The tax on the free copy still has to be paid.
    assert!(is_tapped(&state, plains));
}

#[test]
fn the_tax_is_paid_with_the_kicker() {
    let (mut state, scepter) = scepter_with_chant();
    let first = on_battlefield(&mut state, ALICE, registered(PLAINS));
    let second = on_battlefield(&mut state, ALICE, registered(PLAINS));
    tax_noncreature_spells(&mut state);

    cast_the_copy(&mut state, scepter);
    assert!(kicker_is_offered(&state));
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert!(is_tapped(&state, first));
    assert!(is_tapped(&state, second));
    assert_eq!(white_in_pool(&state), 0);
}

#[test]
fn a_land_that_adds_one_color_is_tapped_before_a_land_that_adds_two() {
    let (mut state, scepter) = scepter_with_chant();
    let foundry = on_battlefield(&mut state, ALICE, registered(SACRED_FOUNDRY));
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));

    cast_the_copy(&mut state, scepter);
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert!(is_tapped(&state, plains));
    assert!(!is_tapped(&state, foundry));
}

#[test]
fn a_land_that_adds_either_of_two_colors_is_tapped_for_the_color_of_the_kicker() {
    let (mut state, scepter) = scepter_with_chant();
    let foundry = on_battlefield(&mut state, ALICE, registered(SACRED_FOUNDRY));

    cast_the_copy(&mut state, scepter);
    kick(&mut state);

    assert!(copy_was_kicked(&state));
    assert!(is_tapped(&state, foundry));
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), 0);
}

/// An artifact with "{T}, Sacrifice this artifact: Add {W}."
fn sacrificed_for_white() -> CardDefinition {
    let ability = ActivatedAbility::mana(
        vec![AbilityCost::TapSelf, AbilityCost::SacrificeSelf],
        vec![ManaProduction::new(ManaType::White, 1)],
    );
    CardDefinition {
        name: "Test Petal".into(),
        card_types: vec![CardType::Artifact],
        abilities: Abilities {
            activated: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    }
}

// CR 601.2b: Alice could sacrifice the artifact for the kicker, so it is
// offered. CR 732.1: the engine does not sacrifice it for her, so the
// kicked copy is not cast.
#[test]
fn a_source_that_is_sacrificed_for_its_mana_is_not_used() {
    let (mut state, scepter) = scepter_with_chant();
    let petal = on_battlefield(&mut state, ALICE, sacrificed_for_white());

    cast_the_copy(&mut state, scepter);
    assert!(kicker_is_offered(&state));
    kick(&mut state);

    assert!(state.battlefield.contains(&petal));
    assert!(state.stack.entries().iter().all(|entry| !state
        .objects
        .get(&entry.source_id())
        .is_some_and(|card| card.is_copy)));
}

// CR 601.2f: Trinisphere makes the copy cost three mana, and CR 601.2g
// lets the caster tap for all of it.
#[test]
fn untapped_lands_pay_a_cost_increase_on_the_copy() {
    let (mut state, scepter) = scepter_with_chant();
    on_battlefield(&mut state, BOB, registered(TRINISPHERE));
    let lands: Vec<ObjectId> = (0..=COST_FLOOR)
        .map(|_| on_battlefield(&mut state, ALICE, registered(PLAINS)))
        .collect();

    cast_the_copy(&mut state, scepter);
    answer(&mut state, DecisionAnswer::Modes(vec![]));

    assert_eq!(state.stack.len(), 1, "the copy was cast");
    let tapped = lands
        .iter()
        .filter(|land| is_tapped(&state, **land))
        .count();
    assert_eq!(tapped, COST_FLOOR);
}

/// An instant that costs {W} and has casualty.
fn casualty_spell() -> CardDefinition {
    CardDefinition {
        name: "Test Casualty".into(),
        mana_cost: Some(ManaCost {
            symbols: vec![ManaSymbol::Colored(Color::White)],
        }),
        card_types: vec![CardType::Instant],
        casting: CastingRules {
            casualty: true,
            ..Default::default()
        },
        ..Default::default()
    }
}

// CR 732.1: the cast is illegal after the land was tapped for it, so the
// mana ability is reversed with the cast.
#[test]
fn the_mana_abilities_of_an_illegal_cast_are_reversed() {
    let mut state = main_phase_game();
    let plains = on_battlefield(&mut state, ALICE, registered(PLAINS));
    let spell = in_hand(&mut state, ALICE, casualty_spell());
    let request = CastRequest {
        object_id: spell,
        targets: Some(vec![]),
        casualty: Some(plains),
        asked: true,
        in_resolution: true,
        ..Default::default()
    };

    let result = advance_cast(&mut state, ALICE, request);

    assert!(matches!(result, Err(ActionError::Illegal(reason)) if reason == INVALID_CASUALTY));
    assert!(!is_tapped(&state, plains));
    assert_eq!(white_in_pool(&state), 0);
    assert!(state.stack.is_empty());
}
