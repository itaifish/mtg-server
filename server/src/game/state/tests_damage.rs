use super::player::STARTING_LIFE_TOTAL;
use super::tests_helper::{add_creature, add_watcher, triggers_from, two_player_game};
use crate::game::event::{DamageTarget, TriggerEvent, TriggerFilter};

const ALICE: &str = "alice";
const BOB: &str = "bob";
const UNKNOWN_PLAYER: &str = "carol";
const DAMAGE: u32 = 3;

fn bob() -> DamageTarget {
    DamageTarget::Player(BOB.into())
}

#[test]
fn damage_to_a_player_causes_life_loss() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);

    state.deal_damage(source, bob(), DAMAGE, false);

    assert_eq!(
        state.get_player(BOB).unwrap().life_total,
        STARTING_LIFE_TOTAL - DAMAGE as i32
    );
}

#[test]
fn damage_to_a_player_emits_damage_dealt_then_life_lost() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let damage_watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);
    let life_watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeLost, vec![]);

    state.deal_damage(source, bob(), DAMAGE, false);

    let sources: Vec<_> = state.pending_triggers.iter().map(|t| t.source_id).collect();
    assert_eq!(sources, vec![damage_watcher, life_watcher]);
}

#[test]
fn damage_to_a_creature_is_marked_and_emits_damage_dealt() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let target = add_creature(&mut state, BOB, 4, 4);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);

    state.deal_damage(source, DamageTarget::Object(target), DAMAGE, false);

    assert_eq!(state.objects[&target].damage_marked, DAMAGE);
    assert_eq!(triggers_from(&state, watcher), 1);
}

#[test]
fn damage_dealt_event_carries_the_combat_flag_and_the_target_kind() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let target = add_creature(&mut state, BOB, 4, 4);
    let combat_to_player_watcher = add_watcher(
        &mut state,
        ALICE,
        TriggerEvent::DamageDealt,
        vec![
            TriggerFilter::IsCombatDamage,
            TriggerFilter::DamageTargetIsPlayer,
        ],
    );

    state.deal_damage(source, bob(), DAMAGE, false);
    state.deal_damage(source, DamageTarget::Object(target), DAMAGE, true);
    assert_eq!(triggers_from(&state, combat_to_player_watcher), 0);

    state.deal_damage(source, bob(), DAMAGE, true);
    assert_eq!(triggers_from(&state, combat_to_player_watcher), 1);
}

#[test]
fn zero_damage_is_not_dealt() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let target = add_creature(&mut state, BOB, 4, 4);
    add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);
    add_watcher(&mut state, ALICE, TriggerEvent::LifeLost, vec![]);

    state.deal_damage(source, bob(), 0, false);
    state.deal_damage(source, DamageTarget::Object(target), 0, true);

    assert_eq!(
        state.get_player(BOB).unwrap().life_total,
        STARTING_LIFE_TOTAL
    );
    assert_eq!(state.objects[&target].damage_marked, 0);
    assert!(state.pending_triggers.is_empty());
}

#[test]
fn damage_to_an_object_that_left_the_battlefield_is_not_dealt() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let target = add_creature(&mut state, BOB, 4, 4);
    state.send_to_graveyard(target);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);

    state.deal_damage(source, DamageTarget::Object(target), DAMAGE, false);

    assert_eq!(state.objects[&target].damage_marked, 0);
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn damage_to_a_player_who_is_not_in_the_game_is_not_dealt() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);
    let watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);

    state.deal_damage(
        source,
        DamageTarget::Player(UNKNOWN_PLAYER.into()),
        DAMAGE,
        false,
    );

    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn deal_damage_to_player_emits_life_lost_and_no_damage_dealt() {
    let mut state = two_player_game();
    let damage_watcher = add_watcher(&mut state, ALICE, TriggerEvent::DamageDealt, vec![]);
    let life_watcher = add_watcher(&mut state, ALICE, TriggerEvent::LifeLost, vec![]);

    state.deal_damage_to_player(BOB, DAMAGE);

    assert_eq!(
        state.get_player(BOB).unwrap().life_total,
        STARTING_LIFE_TOTAL - DAMAGE as i32
    );
    assert_eq!(triggers_from(&state, damage_watcher), 0);
    assert_eq!(triggers_from(&state, life_watcher), 1);
}
