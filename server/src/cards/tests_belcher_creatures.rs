use super::card_by_name;
use super::tests_affinity_support::resolve_all;
use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_belcher_support::{
    payments, BEARS, BELCHER, BLOOM, BOLT, ISLAND, SPECIMEN, TAMESHI, TRAINER,
};
use super::tests_living_end_support::{yes_or_no, YES};
use super::tests_ponza_support::{bob_has_priority, library};
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_graveyard, in_hand, in_library, object, permanent,
    player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::{
    activate_ability, cast_spell_with, check_state_and_triggers, play_land,
};
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const OFFSPRING: u32 = 0;
const TRAINER_MANA: u32 = 2;
const OFFSPRING_MANA: u32 = 4;
const OFFSPRING_SIZE: (i32, i32) = (1, 1);
const SPECIMEN_MANA: u32 = 3;
const SPECIMEN_TOUGHNESS: i32 = 4;
const BOLT_DAMAGE: u32 = 3;
const REANIMATE: usize = 0;
const FIRST_LAND: &str = "Jwari Disruption";
const THOUGHTSEIZE: &str = "Thoughtseize";

fn blue(state: &mut GameState, amount: u32) {
    add_mana(state, ALICE, ManaType::Blue, amount);
}

fn resolve_looking_at_nothing(state: &mut GameState) {
    loop {
        resolve_all(state);
        let Some(decision) = state.pending_decision.as_ref() else {
            return;
        };
        assert!(matches!(decision.kind, DecisionKind::ChooseObjects { .. }));
        choose_objects(state, ALICE, &[]);
    }
}

fn cast_trainer(state: &mut GameState, trainer: ObjectId, offspring: bool) {
    let optional_costs = if offspring { vec![OFFSPRING] } else { vec![] };
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: trainer,
            targets: Some(vec![]),
            optional_costs: Some(optional_costs),
            ..Default::default()
        },
    )
    .unwrap();
}

#[test]
fn thundertrap_trainer_takes_a_noncreature_nonland_card_from_the_top_four() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    let bottom = in_library(&mut state, ALICE, &[BEARS])[0];
    let top = in_library(&mut state, ALICE, &[BEARS, ISLAND, BELCHER, BOLT]);
    blue(&mut state, TRAINER_MANA);

    cast_trainer(&mut state, trainer, false);
    resolve(&mut state);
    resolve(&mut state);
    let mut legal = offered(&state);
    legal.sort_unstable();
    assert_eq!(legal, vec![top[2], top[3]]);
    choose_objects(&mut state, ALICE, &[top[2]]);
    resolve_all(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top[2]]);
    assert_eq!(library(&state, ALICE).last(), Some(&bottom));
    assert!(tokens_named(&state, TRAINER).is_empty());
}

// CR 702.175a: the token copy is 1/1, and its offspring cost was not paid,
// so the token makes no second token.
#[test]
fn thundertrap_trainer_with_offspring_paid_makes_one_token_copy() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    in_library(&mut state, ALICE, &[BEARS, BEARS, BEARS, BEARS]);
    blue(&mut state, TRAINER_MANA + OFFSPRING_MANA);

    cast_trainer(&mut state, trainer, true);
    resolve_looking_at_nothing(&mut state);

    let tokens = tokens_named(&state, TRAINER);
    assert_eq!(tokens.len(), 1);
    assert_eq!(power_toughness(&state, tokens[0]), OFFSPRING_SIZE);
    assert!(state.battlefield.contains(&trainer));
}

fn bolt_at(state: &mut GameState, target: ObjectId) -> ObjectId {
    let bolt = in_hand(state, BOB, BOLT);
    add_mana(state, BOB, ManaType::Red, 1);
    bob_has_priority(state);
    cast_spell_with(
        state,
        BOB,
        CastRequest {
            object_id: bolt,
            targets: Some(vec![object(target)]),
            ..Default::default()
        },
    )
    .unwrap();
    bolt
}

fn flash_specimen(state: &mut GameState, spell: ObjectId) -> ObjectId {
    let specimen = in_hand(state, ALICE, SPECIMEN);
    blue(state, SPECIMEN_MANA);
    state.priority_index = 0;
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: specimen,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    if state.pending_decision.is_some() {
        answer(state, ALICE, DecisionAnswer::Objects(vec![object(spell)]));
    }
    check_state_and_triggers(state);
    specimen
}

#[test]
fn hydroelectric_specimen_takes_the_bolt_meant_for_another_creature() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, BEARS);
    let bolt = bolt_at(&mut state, bears);

    let specimen = flash_specimen(&mut state, bolt);
    let trigger_targets = state
        .stack
        .entries()
        .last()
        .map(|entry| entry.targets.clone());
    assert_eq!(trigger_targets, Some(vec![object(bolt)]));
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    resolve(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert_eq!(
        state.objects[&specimen].damage_marked, BOLT_DAMAGE,
        "the Specimen took the damage"
    );
    assert_eq!(power_toughness(&state, specimen).1, SPECIMEN_TOUGHNESS);
}

// CR 115.7: the new target must be legal for the spell.
#[test]
fn hydroelectric_specimen_leaves_a_spell_that_cannot_target_it_alone() {
    let mut state = game();
    let seize = in_hand(&mut state, ALICE, THOUGHTSEIZE);
    in_hand(&mut state, BOB, BOLT);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: seize,
            targets: Some(vec![player(BOB)]),
            ..Default::default()
        },
    )
    .unwrap();

    flash_specimen(&mut state, seize);
    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);

    let entry = state
        .stack
        .entry(seize)
        .expect("Thoughtseize is on the stack");
    assert_eq!(entry.targets, vec![player(BOB)]);
}

#[test]
fn hydroelectric_specimen_is_played_as_a_land_that_may_enter_untapped() {
    let specimen = card_by_name(SPECIMEN).unwrap();
    let laboratory = specimen.back_face.as_deref().unwrap();
    assert!(laboratory.card_types.contains(&CardType::Land));
}

fn reanimate(state: &mut GameState, tameshi: ObjectId, land: ObjectId, target: ObjectId, x: u32) {
    add_mana(state, ALICE, ManaType::White, 1);
    add_mana(state, ALICE, ManaType::Blue, x);
    activate_ability(
        state,
        ALICE,
        tameshi,
        REANIMATE,
        vec![object(target)],
        &payments(&[(ManaType::Blue, x), (ManaType::White, 1)]),
    )
    .unwrap();
    if state.pending_decision.is_some() {
        choose_land(state, land);
    }
}

fn choose_land(state: &mut GameState, land: ObjectId) {
    let options = match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected the land choice, got {other:?}"),
    };
    let name = &state.objects[&land].definition.name;
    let index = options.iter().position(|option| option == name).unwrap();
    answer(
        state,
        ALICE,
        DecisionAnswer::Modes(vec![u32::try_from(index).unwrap()]),
    );
}

fn played_land(state: &mut GameState) -> ObjectId {
    let land = in_hand(state, ALICE, FIRST_LAND);
    play_land(state, ALICE, land).unwrap();
    land
}

#[test]
fn tameshi_returns_lotus_bloom_for_x_zero_and_draws_for_the_returned_land() {
    let mut state = game();
    let tameshi = permanent(&mut state, ALICE, TAMESHI);
    let land = played_land(&mut state);
    let bloom = in_graveyard(&mut state, ALICE, BLOOM);
    let drawn = in_library(&mut state, ALICE, &[BEARS])[0];

    reanimate(&mut state, tameshi, land, bloom, 0);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&bloom));
    assert!(hand(&state, ALICE).contains(&land));
    assert!(hand(&state, ALICE).contains(&drawn));
}

#[test]
fn tameshi_with_too_small_an_x_leaves_charbelcher_in_the_graveyard() {
    let mut state = game();
    let tameshi = permanent(&mut state, ALICE, TAMESHI);
    let land = played_land(&mut state);
    let belcher = in_graveyard(&mut state, ALICE, BELCHER);

    reanimate(&mut state, tameshi, land, belcher, 0);
    resolve_all(&mut state);

    assert!(graveyard(&state, ALICE).contains(&belcher));
}

// CR 107.3: the mana paid for {X} sets X.
#[test]
fn tameshi_with_x_four_returns_charbelcher() {
    let mut state = game();
    let tameshi = permanent(&mut state, ALICE, TAMESHI);
    let land = played_land(&mut state);
    let belcher = in_graveyard(&mut state, ALICE, BELCHER);
    in_library(&mut state, ALICE, &[BEARS]);

    reanimate(&mut state, tameshi, land, belcher, 4);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&belcher));
}

#[test]
fn tameshi_draws_only_once_each_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, TAMESHI);
    in_library(&mut state, ALICE, &[BEARS, BEARS, BEARS]);
    let first = permanent(&mut state, BOB, ISLAND);
    let second = permanent(&mut state, BOB, ISLAND);

    state.move_object(first, ZoneType::Hand);
    check_state_and_triggers(&mut state);
    resolve_all(&mut state);
    state.move_object(second, ZoneType::Hand);
    check_state_and_triggers(&mut state);
    resolve_all(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 1);
}

#[test]
fn tameshi_does_not_draw_for_a_creature_returned_to_hand() {
    let mut state = game();
    permanent(&mut state, ALICE, TAMESHI);
    in_library(&mut state, ALICE, &[BEARS]);
    let bears = permanent(&mut state, BOB, BEARS);

    state.move_object(bears, ZoneType::Hand);
    check_state_and_triggers(&mut state);
    resolve_all(&mut state);

    assert!(hand(&state, ALICE).is_empty());
}
