use super::tests_affinity_support::resolve_all;
use super::tests_allosaurus_support::choose_objects;
use super::tests_belcher_support::{belch, BELCHER, BOLT, ISLAND, TRAINER};
use super::tests_support::{
    add_mana, attack_bob, cast, game, hand, in_hand, in_library, object, permanent, player,
    resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{BlockerInfo, GameState};

const LIONS: &str = "Savannah Lions";
const BEARS: &str = "Grizzly Bears";
const SNARE: &str = "Spell Snare";
const NARSET: &str = "Narset, Parter of Veils";
const WHIR: &str = "Whir of Invention";
const NARSET_MINUS_TWO: usize = 0;
const BEARS_MANA: u32 = 2;
const SNARE_MANA: u32 = 1;
const TRAINER_MANA: u32 = 2;

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn assert_logged(state: &GameState, expected: &str) {
    let log = log(state);
    assert!(
        log.iter().any(|entry| entry == expected),
        "{expected:?} not in {log:?}"
    );
}

fn cast_without_offspring(state: &mut GameState, trainer: ObjectId) {
    let request = CastRequest {
        object_id: trainer,
        targets: Some(vec![]),
        optional_costs: Some(vec![]),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
}

fn logged_starting_with(state: &GameState, prefix: &str) -> String {
    let log = log(state);
    log.iter()
        .find(|entry| entry.starts_with(prefix))
        .cloned()
        .unwrap_or_else(|| panic!("no entry starts with {prefix:?} in {log:?}"))
}

// CR 509.1
#[test]
fn each_block_is_logged_with_the_blocker_and_the_attacker() {
    let mut state = game();
    let lions = permanent(&mut state, ALICE, LIONS);
    let bears = permanent(&mut state, BOB, BEARS);
    attack_bob(&mut state, &[lions]);
    resolve(&mut state);

    declare_blockers(
        &mut state,
        BOB,
        vec![BlockerInfo {
            object_id: bears,
            blocking: lions,
            removed: false,
        }],
    )
    .unwrap();

    assert_logged(&state, &format!("{BEARS} blocked {LIONS}"));
}

// CR 602.2
#[test]
fn an_activated_ability_is_logged_with_its_targets_as_it_goes_on_the_stack() {
    let mut state = game();
    let belcher = permanent(&mut state, ALICE, BELCHER);
    in_library(&mut state, ALICE, &[BEARS]);

    belch(&mut state, belcher, player(BOB));

    let entry = logged_starting_with(&state, &format!("Alice activated {BELCHER}"));
    assert!(
        entry.starts_with(&format!(
            "Alice activated {BELCHER} targeting Bob: {{3}}, {{T}}: "
        )),
        "{entry:?}"
    );
}

// CR 602.2, 606.2
#[test]
fn a_loyalty_ability_is_logged_as_it_goes_on_the_stack() {
    let mut state = game();
    let narset = permanent(&mut state, ALICE, NARSET);
    in_library(&mut state, ALICE, &[BEARS]);

    activate_ability(&mut state, ALICE, narset, NARSET_MINUS_TWO, vec![], &[]).unwrap();

    logged_starting_with(&state, &format!("Alice activated {NARSET}: -2: "));
}

// CR 701.20a
#[test]
fn the_card_thundertrap_trainer_reveals_is_logged() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    let top = in_library(&mut state, ALICE, &[ISLAND, WHIR, BOLT]);
    add_mana(&mut state, ALICE, ManaType::Blue, TRAINER_MANA);

    cast_without_offspring(&mut state, trainer);
    resolve(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[top[1]]);
    resolve_all(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top[1]]);
    assert_logged(
        &state,
        &format!("Alice revealed {WHIR} and put it into their hand"),
    );
}

#[test]
fn taking_no_card_logs_no_reveal() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    in_library(&mut state, ALICE, &[ISLAND, WHIR, BOLT]);
    add_mana(&mut state, ALICE, ManaType::Blue, TRAINER_MANA);

    cast_without_offspring(&mut state, trainer);
    resolve(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);
    resolve_all(&mut state);

    assert!(
        !log(&state).iter().any(|entry| entry.contains("revealed")),
        "{:?}",
        log(&state)
    );
}

// CR 701.6a
#[test]
fn the_spell_that_spell_snare_counters_is_logged() {
    let mut state = game();
    let bears = in_hand(&mut state, ALICE, BEARS);
    let snare = in_hand(&mut state, ALICE, SNARE);
    add_mana(&mut state, ALICE, ManaType::Green, BEARS_MANA);
    add_mana(&mut state, ALICE, ManaType::Blue, SNARE_MANA);

    cast(&mut state, ALICE, bears, vec![]).unwrap();
    cast(&mut state, ALICE, snare, vec![object(bears)]).unwrap();
    resolve(&mut state);

    assert_logged(&state, &format!("{BEARS} was countered"));
}
