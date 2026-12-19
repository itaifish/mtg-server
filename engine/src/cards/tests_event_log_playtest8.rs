use super::tests_affinity_support::paid;
use super::tests_allosaurus_support::choose_objects;
use super::tests_burn_support::{cast_palm, creature_hits, BEARS};
use super::tests_grixis_support::{settle, ARCHON};
use super::tests_support::{add_mana, cast, game, in_hand, permanent, resolve, ALICE, BOB};
use crate::engine::actions::activate_ability;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const SUSPEND: usize = 0;
const ARCHON_MANA: u32 = 8;
const LIVING_END_SUSPEND_MANA: u32 = 4;

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn position(log: &[String], line: &str) -> usize {
    log.iter()
        .position(|entry| entry == line)
        .unwrap_or_else(|| panic!("{line:?} not in {log:?}"))
}

// CR 702.62a
#[test]
fn suspending_a_card_logs_its_time_counters() {
    let mut state = game();
    let living_end = in_hand(&mut state, ALICE, "Living End");
    add_mana(&mut state, ALICE, ManaType::Black, LIVING_END_SUSPEND_MANA);

    activate_ability(
        &mut state,
        ALICE,
        living_end,
        SUSPEND,
        vec![],
        &[
            paid(ManaType::Black, 2),
            paid(ManaType::Black, 1),
            paid(ManaType::Black, 1),
        ],
    )
    .unwrap();

    position(
        &log(&state),
        "Alice suspended Living End with 3 time counters",
    );
}

// CR 608.2: the lines of what a triggered ability did follow the line
// that names its source.
#[test]
fn a_resolving_triggered_ability_names_its_source_before_its_effects() {
    let mut state = game();
    let archon = in_hand(&mut state, ALICE, ARCHON);
    add_mana(&mut state, ALICE, ManaType::Black, ARCHON_MANA);
    cast(&mut state, ALICE, archon, vec![]).unwrap();
    settle(&mut state);
    settle(&mut state);

    let log = log(&state);
    let resolved = position(&log, "Archon of Cruelty's ability resolved");
    assert!(resolved < position(&log, "Bob lost 3 life"), "{log:?}");
}

// CR 609.7a, 615.1a: the chosen source and the prevented damage are logged.
#[test]
fn deflecting_palm_logs_the_chosen_source_and_the_prevented_damage() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, BEARS);
    cast_palm(&mut state, ALICE);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[bears]);

    creature_hits(&mut state, bears, ALICE);

    let log = log(&state);
    position(
        &log,
        "Alice chose Grizzly Bears as the source for Deflecting Palm",
    );
    let prevented = position(
        &log,
        "Deflecting Palm prevented 2 damage that Grizzly Bears would deal to Alice",
    );
    assert!(prevented < position(&log, "Deflecting Palm dealt 2 damage to Bob"));
}
