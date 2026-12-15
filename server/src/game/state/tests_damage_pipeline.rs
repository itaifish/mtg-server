use std::collections::BTreeMap;

use super::player::STARTING_LIFE_TOTAL;
use super::tests_helper::{add_creature, add_object, add_watcher, triggers_from, two_player_game};
use crate::game::card::{CardDefinition, CardType};
use crate::game::counter::CounterType;
use crate::game::event::{DamageTarget, TriggerEvent};
use crate::game::keyword::Keyword;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn with_keyword(mut definition: CardDefinition, keyword: Keyword) -> CardDefinition {
    definition.keywords = BTreeMap::from([(keyword, 1)]);
    definition
}

fn on_battlefield(state: &mut GameState, owner: &str, definition: CardDefinition) -> u64 {
    let id = add_object(state, owner, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

#[test]
fn lifelink_gains_life_for_the_source_controller() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Lifelink, 1);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeGained, vec![]);

    state.deal_damage(source, DamageTarget::Player(BOB.into()), 3, false);

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE_TOTAL + 3
    );
    assert_eq!(
        state.get_player(BOB).unwrap().life_total,
        STARTING_LIFE_TOTAL - 3
    );
    assert_eq!(state.turn_trackers.life_gained_by(ALICE), 3);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn deathtouch_marks_the_creature_for_the_next_state_based_check() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 1, 1);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Deathtouch, 1);
    let target = add_creature(&mut state, BOB, 5, 5);

    state.deal_damage(source, DamageTarget::Object(target), 1, false);

    assert!(state.objects[&target].damaged_by_deathtouch);
    assert_eq!(state.objects[&target].damage_marked, 1);
}

#[test]
fn damage_to_a_planeswalker_removes_loyalty() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 4, 4);
    let planeswalker = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            name: "Ajani".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(5),
            ..Default::default()
        },
    );

    state.deal_damage(source, DamageTarget::Object(planeswalker), 2, false);

    assert_eq!(state.objects[&planeswalker].loyalty_counters, 3);
}

#[test]
fn damage_to_a_battle_removes_defense_counters() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 4, 4);
    let battle = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            name: "Invasion".into(),
            card_types: vec![CardType::Battle],
            defense: Some(5),
            ..Default::default()
        },
    );

    state.deal_damage(source, DamageTarget::Object(battle), 2, false);

    assert_eq!(state.objects[&battle].defense_counters, 3);
}

#[test]
fn damage_to_a_noncreature_artifact_has_no_result() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 4, 4);
    let artifact = on_battlefield(
        &mut state,
        BOB,
        CardDefinition {
            name: "Artifact".into(),
            card_types: vec![CardType::Artifact],
            ..Default::default()
        },
    );

    state.deal_damage(source, DamageTarget::Object(artifact), 3, false);

    assert_eq!(state.objects[&artifact].damage_marked, 0);
    assert!(!state.objects[&artifact].damaged_by_deathtouch);
}

#[test]
fn lifelink_does_not_gain_life_when_no_damage_is_dealt() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 0, 1);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Lifelink, 1);

    state.deal_damage(source, DamageTarget::Player(BOB.into()), 0, false);

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE_TOTAL
    );
    assert_eq!(state.turn_trackers.life_gained_by(ALICE), 0);
}

#[test]
fn lifelink_from_a_keyword_counter_uses_the_counter() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 2, 2);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .add_counters(CounterType::Lifelink, 1);

    state.deal_damage(source, DamageTarget::Player(BOB.into()), 2, false);

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE_TOTAL + 2
    );
}

#[test]
fn lifelink_on_a_token_still_works() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 2, 2);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Lifelink, 1);
    let target = on_battlefield(
        &mut state,
        BOB,
        with_keyword(
            CardDefinition {
                name: "Wall".into(),
                card_types: vec![CardType::Creature],
                power: Some(0),
                toughness: Some(4),
                ..Default::default()
            },
            Keyword::Defender,
        ),
    );

    state.deal_damage(source, DamageTarget::Object(target), 2, true);

    assert_eq!(
        state.get_player(ALICE).unwrap().life_total,
        STARTING_LIFE_TOTAL + 2
    );
}
