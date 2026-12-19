use std::collections::HashMap;

use super::tests_helper::{add_object, two_player_game};
use super::{lore_counter, GameState, SAGA_SUBTYPE};
use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::TriggerEvent;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const FINAL_CHAPTER: u32 = 2;

fn chapter(number: u32) -> TriggeredAbility {
    TriggeredAbility {
        trigger: TriggerEvent::Chapter(number),
        filters: vec![],
        effect: Effect::GainLife {
            amount: Value::Constant(1),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: format!("Chapter {number}"),
    }
}

fn saga(state: &mut GameState, owner: &str) -> ObjectId {
    let definition = CardDefinition {
        name: "Test Saga".into(),
        card_types: vec![CardType::Enchantment],
        subtypes: vec![SAGA_SUBTYPE.into()],
        abilities: Abilities {
            triggered: HashMap::from([(ZoneType::Battlefield, vec![chapter(1), chapter(2)])]),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

fn lore(state: &GameState, id: ObjectId) -> u32 {
    state.objects[&id].counter_count(&lore_counter())
}

// CR 714.2b: a chapter triggers when the count reaches its number.
#[test]
fn each_lore_counter_triggers_the_chapter_it_reaches() {
    let mut state = two_player_game();
    let id = saga(&mut state, ALICE);

    state.add_lore_counters(id, 1);
    assert_eq!(state.pending_triggers.len(), 1);
    state.add_lore_counters(id, 1);
    assert_eq!(state.pending_triggers.len(), 2);
    assert_eq!(state.pending_triggers[1].description, "Chapter 2");
}

// CR 714.4: the Saga stays while its final chapter waits to resolve.
#[test]
fn a_saga_is_sacrificed_only_after_its_final_chapter_leaves_the_stack() {
    let mut state = two_player_game();
    let id = saga(&mut state, ALICE);
    state.add_lore_counters(id, FINAL_CHAPTER);
    assert_eq!(lore(&state, id), FINAL_CHAPTER);

    assert!(!state.sacrifice_finished_sagas());
    state.pending_triggers.clear();
    assert!(state.sacrifice_finished_sagas());
    assert!(state.player_zones[ALICE].graveyard.contains(&id));
}

// CR 714.3b: only the active player's Sagas get a lore counter.
#[test]
fn the_precombat_main_phase_adds_lore_to_the_active_players_sagas() {
    let mut state = two_player_game();
    let mine = saga(&mut state, ALICE);
    let theirs = saga(&mut state, BOB);

    state.add_precombat_lore_counters();

    assert_eq!(lore(&state, mine), 1);
    assert_eq!(lore(&state, theirs), 0);
}
