use super::event_log::EVENT_LOG_CAPACITY;
use super::tests_helper::{add_creature, add_to_hand, stack_library, two_player_game};
use super::{AttackTarget, GameState};
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::stack::{SpellTarget, StackEntry};
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const BOLT_DAMAGE: u32 = 3;
const NO_X: u32 = 0;
const EVENT_LOG_FIELD: &str = "event_log";

fn log_texts(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn start_phase(state: &mut GameState, phase: Phase) {
    state.emit_event(&GameEvent::PhaseStarted {
        phase,
        active_player: ALICE.into(),
    });
}

#[test]
fn cast_names_the_caster_the_spell_and_its_targets() {
    let mut state = two_player_game();
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);
    state.push_to_stack(StackEntry::spell(
        bolt,
        ALICE,
        vec![SpellTarget::Player(BOB.into())],
        NO_X,
    ));

    state.emit_event(&GameEvent::SpellCast {
        object_id: bolt,
        controller: ALICE.into(),
    });

    assert_eq!(
        log_texts(&state),
        ["Alice cast Lightning Bolt targeting Bob"]
    );
}

#[test]
fn cast_without_targets_names_no_target() {
    let mut state = two_player_game();
    let bears = add_to_hand(&mut state, "Grizzly Bears", ALICE);
    state.push_to_stack(StackEntry::spell(bears, ALICE, vec![], NO_X));

    state.emit_event(&GameEvent::SpellCast {
        object_id: bears,
        controller: ALICE.into(),
    });

    assert_eq!(log_texts(&state), ["Alice cast Grizzly Bears"]);
}

#[test]
fn damage_to_a_player_logs_the_damage_and_the_life_loss() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, ALICE, 3, 3);

    state.deal_damage(source, DamageTarget::Player(BOB.into()), BOLT_DAMAGE, false);

    assert_eq!(
        log_texts(&state),
        ["Test Creature dealt 3 damage to Bob", "Bob lost 3 life"]
    );
}

#[test]
fn life_gain_is_logged() {
    let mut state = two_player_game();

    state.gain_life(ALICE, 2);

    assert_eq!(log_texts(&state), ["Alice gained 2 life"]);
}

#[test]
fn land_from_hand_is_logged_as_played() {
    let mut state = two_player_game();
    let mountain = add_to_hand(&mut state, "Mountain", ALICE);

    state.move_object(mountain, ZoneType::Battlefield);

    assert_eq!(log_texts(&state), ["Alice played Mountain"]);
}

#[test]
fn creature_that_goes_to_the_graveyard_from_the_battlefield_died() {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    assert_eq!(log_texts(&state), ["Test Creature died"]);
}

#[test]
fn repeated_draws_share_one_entry_and_name_no_card() {
    let mut state = two_player_game();
    stack_library(&mut state, ALICE, &["Mountain", "Lightning Bolt", "Forest"]);

    for _ in 0..3 {
        state.draw_card(ALICE);
    }

    assert_eq!(
        log_texts(&state),
        [
            "Alice drew a card",
            "Alice drew a card",
            "Alice drew a card"
        ]
    );
}

#[test]
fn move_between_hidden_zones_is_not_logged() {
    let mut state = two_player_game();
    let bolt = add_to_hand(&mut state, "Lightning Bolt", ALICE);

    state.move_object(bolt, ZoneType::Library);

    assert!(log_texts(&state).is_empty());
}

#[test]
fn mana_is_not_logged() {
    let mut state = two_player_game();

    state.add_mana(ALICE, ManaType::Red, 1);

    assert!(log_texts(&state).is_empty());
}

#[test]
fn attack_names_the_attackers() {
    let mut state = two_player_game();
    let first = add_creature(&mut state, ALICE, 2, 2);
    let second = add_creature(&mut state, ALICE, 1, 1);

    state.emit_event(&GameEvent::Attacking {
        player_id: ALICE.into(),
        attackers: vec![
            (first, AttackTarget::Player(BOB.into())),
            (second, AttackTarget::Player(BOB.into())),
        ],
    });

    assert_eq!(
        log_texts(&state),
        ["Alice attacked with Test Creature, Test Creature"]
    );
}

#[test]
fn step_with_no_event_is_replaced_by_the_next_step() {
    let mut state = two_player_game();

    start_phase(&mut state, Phase::Beginning(BeginningStep::Untap));
    start_phase(&mut state, Phase::Beginning(BeginningStep::Upkeep));
    start_phase(&mut state, Phase::Beginning(BeginningStep::Draw));

    assert_eq!(
        log_texts(&state),
        [
            "Turn 1, Alice: untap step",
            "Turn 1, Alice: upkeep step",
            "Turn 1, Alice: draw step"
        ]
    );
}

#[test]
fn step_with_an_event_stays_in_the_log() {
    let mut state = two_player_game();

    start_phase(&mut state, Phase::Beginning(BeginningStep::Draw));
    state.gain_life(ALICE, 1);
    start_phase(&mut state, Phase::PrecombatMain);

    assert_eq!(
        log_texts(&state),
        [
            "Turn 1, Alice: draw step",
            "Alice gained 1 life",
            "Turn 1, Alice: precombat main phase"
        ]
    );
}

#[test]
fn log_keeps_only_the_latest_entries() {
    let mut state = two_player_game();
    let extra = 5;

    for amount in 1..=(EVENT_LOG_CAPACITY + extra) as u32 {
        state.gain_life(ALICE, amount);
    }

    let entries: Vec<_> = state.event_log.entries().collect();
    assert_eq!(entries.len(), EVENT_LOG_CAPACITY);
    assert_eq!(entries[0].sequence, extra as u64);
    assert_eq!(entries[0].display_text(), "Alice gained 6 life");
    assert!(entries
        .windows(2)
        .all(|pair| pair[1].sequence == pair[0].sequence + 1));
}

#[test]
fn game_saved_before_the_log_loads_with_an_empty_log() {
    let mut state = two_player_game();
    state.gain_life(ALICE, 1);
    let mut saved = serde_json::to_value(&state).unwrap();
    saved.as_object_mut().unwrap().remove(EVENT_LOG_FIELD);

    let loaded: GameState = serde_json::from_value(saved).unwrap();

    assert!(log_texts(&loaded).is_empty());
}
