use super::tests_affinity_support::resolve_all;
use super::tests_allosaurus_support::choose_objects;
use super::tests_belcher_support::{
    belch, payments, BEARS, BELCHER, BLOOM, BOLT, ISLAND, STARTING_LIFE, TAMESHI, TRAINER,
};
use super::tests_ponza_support::{bob_has_priority, library};
use super::tests_support::{
    add_mana, answer, game, graveyard, in_graveyard, in_hand, in_library, life, object, permanent,
    player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::tests_support::keep_trigger_order;
use crate::engine::actions::{activate_ability, cast_spell_with, play_land, ActionError};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const OFFSPRING: u32 = 0;
const TRAINER_WITH_OFFSPRING_MANA: u32 = 6;
const TRAINER_MANA: u32 = 2;
const OFFSPRING_SIZE: (i32, i32) = (1, 1);
const REANIMATE: usize = 0;
const BELCH: usize = 0;
const FIRST_LAND: &str = "Jwari Disruption";
const ILLEGAL_TARGET: &str = "illegal target";
const NONLAND_REVEALED: i32 = 2;
const OFFSPRING_TEXT: &str = "offspring";
const MOUNTAIN_DOUBLING: &str = "double that damage if the land is a Mountain";
const BOTTOM_IN_ANY_ORDER: &str = "on the bottom of your library in any order";

fn cast_trainer(state: &mut GameState, offspring: bool) -> ObjectId {
    let trainer = in_hand(state, ALICE, TRAINER);
    let (optional_costs, mana) = if offspring {
        (vec![OFFSPRING], TRAINER_WITH_OFFSPRING_MANA)
    } else {
        (vec![], TRAINER_MANA)
    };
    add_mana(state, ALICE, ManaType::Blue, mana);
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
    trainer
}

fn bolt(state: &mut GameState, target: ObjectId) {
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
}

fn resolve_taking_nothing(state: &mut GameState) {
    loop {
        resolve_all(state);
        keep_trigger_order(state);
        if state.pending_decision.is_none() {
            if state.stack.is_empty() {
                return;
            }
            continue;
        }
        choose_objects(state, ALICE, &[]);
    }
}

fn ability_descriptions(state: &GameState) -> Vec<String> {
    state
        .stack
        .entries()
        .iter()
        .filter_map(|entry| match &entry.kind {
            StackEntryKind::Ability { description, .. } => Some(description.clone()),
            _ => None,
        })
        .collect()
}

// CR 702.175a, 608.2h: the token is a copy of the Trainer as it last
// existed on the battlefield.
#[test]
fn thundertrap_trainer_bolted_in_response_still_makes_its_offspring_token() {
    let mut state = game();
    in_library(&mut state, ALICE, &[BEARS, BEARS, BEARS, BEARS]);
    let trainer = cast_trainer(&mut state, true);
    resolve(&mut state);
    keep_trigger_order(&mut state);

    bolt(&mut state, trainer);
    resolve(&mut state);
    assert!(graveyard(&state, ALICE).contains(&trainer));
    resolve_taking_nothing(&mut state);

    let tokens = tokens_named(&state, TRAINER);
    assert_eq!(tokens.len(), 1);
    assert_eq!(power_toughness(&state, tokens[0]), OFFSPRING_SIZE);
}

// CR 603.4, 702.175a: "if its offspring cost was paid" is checked as the
// creature enters, so no offspring trigger goes on the stack without it.
#[test]
fn thundertrap_trainer_without_offspring_puts_only_its_look_trigger_on_the_stack() {
    let mut state = game();
    cast_trainer(&mut state, false);
    resolve(&mut state);

    let descriptions = ability_descriptions(&state);
    assert_eq!(descriptions.len(), 1);
    assert!(!descriptions[0].contains(OFFSPRING_TEXT));
}

#[test]
fn thundertrap_trainer_with_offspring_shows_the_offspring_trigger() {
    let mut state = game();
    cast_trainer(&mut state, true);
    resolve(&mut state);
    keep_trigger_order(&mut state);

    let descriptions = ability_descriptions(&state);
    assert_eq!(descriptions.len(), 2);
    assert!(descriptions
        .iter()
        .any(|description| description.contains(OFFSPRING_TEXT)));
}

// Goblin Charbelcher: "Put the revealed cards on the bottom of your library
// in any order."
#[test]
fn goblin_charbelcher_lets_its_controller_order_the_revealed_cards() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let cards = in_library(&mut state, ALICE, &[BEARS, ISLAND, BOLT, BOLT]);
    let (bears, island, lower_bolt, top_bolt) = (cards[0], cards[1], cards[2], cards[3]);

    belch(&mut state, belcher, player(BOB));
    resolve(&mut state);
    let offered = match &state.pending_decision.as_ref().expect("an order").kind {
        DecisionKind::OrderObjects { objects } => objects.clone(),
        other => panic!("expected an order, got {other:?}"),
    };
    assert_eq!(offered, vec![top_bolt, lower_bolt, island]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Order(vec![top_bolt, island, lower_bolt]),
    );

    assert_eq!(
        library(&state, ALICE),
        vec![top_bolt, island, lower_bolt, bears]
    );
    assert_eq!(life(&state, BOB), STARTING_LIFE - NONLAND_REVEALED);
}

#[test]
fn goblin_charbelcher_puts_a_lone_revealed_land_back_without_asking() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    let cards = in_library(&mut state, ALICE, &[BEARS, ISLAND]);

    belch(&mut state, belcher, player(BOB));
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(library(&state, ALICE), vec![cards[1], cards[0]]);
}

#[test]
fn goblin_charbelcher_description_names_the_mountain_and_the_bottom() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);

    let description = for_player(&state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index: BELCH,
                description,
                ..
            } if object_id == belcher => Some(description),
            _ => None,
        })
        .expect("Goblin Charbelcher's ability is listed");

    assert!(description.contains(MOUNTAIN_DOUBLING));
    assert!(description.contains(BOTTOM_IN_ANY_ORDER));
}

fn tameshi_with_land(state: &mut GameState) -> (ObjectId, ObjectId) {
    let tameshi = permanent(state, ALICE, TAMESHI);
    let land = in_hand(state, ALICE, FIRST_LAND);
    play_land(state, ALICE, land).unwrap();
    (tameshi, land)
}

fn reanimate(
    state: &mut GameState,
    tameshi: ObjectId,
    target: ObjectId,
    x: u32,
) -> Result<(), ActionError> {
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
}

// CR 601.2b, 601.2c, 602.2b: X is announced before the target is chosen,
// so a card with a greater mana value is not a legal target.
#[test]
fn tameshi_refuses_a_target_whose_mana_value_is_above_x() {
    let mut state = game();
    let (tameshi, land) = tameshi_with_land(&mut state);
    let belcher = in_graveyard(&mut state, ALICE, BELCHER);

    let result = reanimate(&mut state, tameshi, belcher, 0);

    assert!(matches!(result, Err(ActionError::Illegal(message)) if message == ILLEGAL_TARGET));
    assert!(graveyard(&state, ALICE).contains(&belcher));
    assert!(state.battlefield.contains(&land));
    assert!(state.stack.is_empty());
}

#[test]
fn tameshi_lists_every_artifact_card_some_x_can_return() {
    let mut state = game();
    let (tameshi, _) = tameshi_with_land(&mut state);
    let belcher = in_graveyard(&mut state, ALICE, BELCHER);
    let bloom = in_graveyard(&mut state, ALICE, BLOOM);

    let listed = for_player(&state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index: REANIMATE,
                target_requirements,
                ..
            } if object_id == tameshi => Some(target_requirements[0].legal_targets.clone()),
            _ => None,
        })
        .expect("Tameshi's ability is listed");

    assert!(listed.contains(&SpellTarget::Object(belcher)));
    assert!(listed.contains(&SpellTarget::Object(bloom)));
}
