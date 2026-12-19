use super::spells::CHARGE;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_graveyard, in_hand, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{cast_spell_with, pass_priority, play_land};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::{AbilityEffect, MOUNTAIN, PLAINS};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const STARTING_LIFE: i32 = 20;

pub(super) fn paid_with(mana: &[ManaType]) -> SymbolPayment {
    SymbolPayment {
        paid_with: mana.to_vec(),
    }
}

fn subtypes(state: &GameState, object_id: ObjectId) -> Vec<String> {
    state.effective_card(object_id).unwrap().subtypes
}

/// The mana types that the mana abilities of a permanent add.
fn produced(state: &GameState, object_id: ObjectId) -> Vec<ManaType> {
    state
        .effective_card(object_id)
        .unwrap()
        .activated_abilities(ZoneType::Battlefield)
        .into_iter()
        .filter_map(|ability| match ability.effect {
            AbilityEffect::AddMana(productions)
            | AbilityEffect::AddManaWithEffect {
                produced: productions,
                ..
            } => Some(productions),
            AbilityEffect::AddManaConditional { base, .. } => Some(base),
            AbilityEffect::Effect(_) => None,
        })
        .flatten()
        .map(|production| production.mana_type)
        .collect()
}

fn cast_blood_moon(state: &mut GameState) -> ObjectId {
    let moon = in_hand(state, ALICE, "Blood Moon");
    add_mana(state, ALICE, ManaType::Red, 3);
    cast(state, ALICE, moon, vec![]).unwrap();
    resolve(state);
    moon
}

#[test]
fn blood_moon_makes_nonbasic_lands_mountains() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let plains = permanent(&mut state, BOB, "Plains");

    let moon = cast_blood_moon(&mut state);

    assert!(state.battlefield.contains(&moon));
    assert_eq!(subtypes(&state, foundry), [MOUNTAIN]);
    assert_eq!(produced(&state, foundry), [ManaType::Red]);
    assert_eq!(subtypes(&state, plains), [PLAINS]);
}

#[test]
fn blood_moon_removes_the_enters_text_of_a_nonbasic_land() {
    let mut state = game();
    cast_blood_moon(&mut state);
    let foundry = in_hand(&mut state, ALICE, "Sacred Foundry");

    play_land(&mut state, ALICE, foundry).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.battlefield.contains(&foundry));
    assert!(!state.objects[&foundry].tapped);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn blood_moon_ends_when_it_leaves_the_battlefield() {
    let mut state = game();
    let foundry = permanent(&mut state, BOB, "Sacred Foundry");
    let moon = cast_blood_moon(&mut state);

    state.send_to_graveyard(moon);

    assert_eq!(subtypes(&state, foundry), [MOUNTAIN, PLAINS]);
    assert_eq!(produced(&state, foundry), [ManaType::Red, ManaType::White]);
}

#[test]
fn galvanic_discharge_deals_damage_equal_to_the_energy_paid() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, discharge, vec![object(giant)]).unwrap();
    resolve(&mut state);

    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.kind, DecisionKind::ChooseNumber { min: 0, max: 3 });
    answer(&mut state, ALICE, DecisionAnswer::Number(3));

    assert_eq!(graveyard(&state, BOB), [giant]);
    assert_eq!(graveyard(&state, ALICE), [discharge]);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn galvanic_discharge_keeps_the_energy_that_is_not_paid() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, discharge, vec![object(giant)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(1));

    assert_eq!(state.objects[&giant].damage_marked, 1);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 2);
}

#[test]
fn thraben_charm_asks_for_its_mode_and_deals_twice_the_creature_count() {
    let mut state = game();
    permanent(&mut state, ALICE, "Savannah Lions");
    permanent(&mut state, ALICE, "Savannah Lions");
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, charm, vec![]).unwrap();
    let decision = state.pending_decision.as_ref().unwrap();
    assert!(matches!(
        decision.kind,
        DecisionKind::ChooseMode { min: 1, max: 1, .. }
    ));
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(giant)]),
    );

    assert!(state.stack.contains(&charm));
    resolve(&mut state);
    assert_eq!(graveyard(&state, BOB), [giant]);
}

#[test]
fn thraben_charm_destroys_target_enchantment() {
    let mut state = game();
    let moon = permanent(&mut state, BOB, "Blood Moon");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: charm,
            modes: Some(vec![1]),
            targets: Some(vec![object(moon)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [moon]);
}

#[test]
fn thraben_charm_exiles_any_number_of_target_players_graveyards() {
    let mut state = game();
    let hers = in_graveyard(&mut state, ALICE, "Plains");
    let his = in_graveyard(&mut state, BOB, "Forest");
    let charm = in_hand(&mut state, ALICE, "Thraben Charm");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: charm,
            modes: Some(vec![2]),
            targets: Some(vec![player(ALICE), player(BOB)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&hers) && state.exile.contains(&his));
    assert!(graveyard(&state, BOB).is_empty());
    assert_eq!(graveyard(&state, ALICE), [charm]);
}

fn cast_chalice(state: &mut GameState, x: usize) -> ObjectId {
    let chalice = in_hand(state, ALICE, "Chalice of the Void");
    add_mana(state, ALICE, ManaType::Colorless, 2 * x as u32);
    let for_x = paid_with(&vec![ManaType::Colorless; x]);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: chalice,
            payment: (x > 0).then(|| vec![for_x.clone(), for_x]),
            targets: Some(vec![]),
            x: Some(x as u32),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    chalice
}

fn bob_bolts_alice(state: &mut GameState) -> ObjectId {
    let bolt = in_hand(state, BOB, "Lightning Bolt");
    add_mana(state, BOB, ManaType::Red, 1);
    pass_priority(state, ALICE).unwrap();
    cast(state, BOB, bolt, vec![player(ALICE)]).unwrap();
    bolt
}

#[test]
fn chalice_of_the_void_enters_with_x_counters_and_counters_spells_of_that_mana_value() {
    let mut state = game();
    let chalice = cast_chalice(&mut state, 1);
    let charge = CounterType::Named(CHARGE.into());
    assert_eq!(state.objects[&chalice].counter_count(&charge), 1);

    let bolt = bob_bolts_alice(&mut state);
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(graveyard(&state, BOB), [bolt]);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn chalice_of_the_void_with_no_counters_lets_a_one_mana_spell_resolve() {
    let mut state = game();
    let chalice = cast_chalice(&mut state, 0);
    assert!(state.battlefield.contains(&chalice));

    bob_bolts_alice(&mut state);
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 3);
}

fn cast_cost(state: &GameState, object_id: ObjectId) -> Vec<String> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                mana_cost,
                ..
            } if id == object_id => Some(mana_cost.symbol_strings()),
            _ => None,
        })
        .unwrap()
}

#[test]
fn trinisphere_makes_a_one_mana_spell_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, bolt), ["{R}", "{2}"]);
    assert_illegal(
        cast(&mut state, ALICE, bolt, vec![player(BOB)]),
        NOT_ENOUGH_MANA,
    );

    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

#[test]
fn trinisphere_does_nothing_while_it_is_tapped() {
    let mut state = game();
    let trinisphere = permanent(&mut state, BOB, "Trinisphere");
    state.objects.get_mut(&trinisphere).unwrap().tapped = true;
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, bolt), ["{R}"]);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
}

#[test]
fn dismember_is_paid_with_life_and_gives_minus_five_minus_five() {
    let mut state = game();
    let giant = permanent(&mut state, BOB, "Hill Giant");
    let dismember = in_hand(&mut state, ALICE, "Dismember");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    cast(&mut state, ALICE, dismember, vec![object(giant)]).unwrap();
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 4);
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), [giant]);
}

#[test]
fn dismember_is_paid_with_black_mana_when_the_pool_has_it() {
    let mut state = game();
    let wurm = permanent(&mut state, BOB, "Craw Wurm");
    let dismember = in_hand(&mut state, ALICE, "Dismember");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, dismember, vec![object(wurm)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
    assert_eq!(graveyard(&state, BOB), [wurm]);
}
