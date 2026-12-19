use super::tests_belcher_support::{BEARS, TRAINER};
use super::tests_rakdos_support::settle;
use super::tests_support::{add_mana, game, in_hand, in_library, player, ALICE, BOB};
use crate::engine::actions::cast_spell_with;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const CHANT: &str = "Orim's Chant";
const CURE: &str = "Dewdrop Cure";
const FIRST_OPTIONAL_COST: u32 = 0;
/// {W} and kicker {W}.
const CHANT_MANA_WITH_KICKER: u32 = 2;
/// {1}{U} and offspring {4}.
const TRAINER_MANA_WITH_OFFSPRING: u32 = 6;
/// {2}{W}.
const CURE_MANA: u32 = 3;
const TRAINER_ENTERED: &str = "Thundertrap Trainer entered the battlefield";
const TOKEN_ENTERED: &str = "A token copy of Thundertrap Trainer entered the battlefield";

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn count_logged(state: &GameState, text: &str) -> usize {
    log(state).iter().filter(|entry| *entry == text).count()
}

fn cast_with(
    state: &mut GameState,
    object_id: ObjectId,
    targets: Vec<SpellTarget>,
    optional_costs: Vec<u32>,
) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(targets),
            optional_costs: Some(optional_costs),
            ..Default::default()
        },
    )
    .unwrap();
}

// CR 702.33d: the log says that the spell was kicked.
#[test]
fn a_kicked_spell_is_logged_with_its_kicker() {
    let mut state = game();
    let chant = in_hand(&mut state, ALICE, CHANT);
    add_mana(&mut state, ALICE, ManaType::White, CHANT_MANA_WITH_KICKER);

    cast_with(
        &mut state,
        chant,
        vec![player(BOB)],
        vec![FIRST_OPTIONAL_COST],
    );

    assert_eq!(
        log(&state).last().map(String::as_str),
        Some("Alice cast Orim's Chant with kicker targeting Bob")
    );
}

// CR 702.33d: a spell cast without its kicker is logged as before.
#[test]
fn a_spell_cast_without_its_kicker_is_logged_without_it() {
    let mut state = game();
    let chant = in_hand(&mut state, ALICE, CHANT);
    add_mana(&mut state, ALICE, ManaType::White, CHANT_MANA_WITH_KICKER);

    cast_with(&mut state, chant, vec![player(BOB)], vec![]);

    assert_eq!(
        log(&state).last().map(String::as_str),
        Some("Alice cast Orim's Chant targeting Bob")
    );
}

// CR 601.2b, 702.174a: gift is an additional cost, and the log names it.
#[test]
fn a_spell_cast_with_its_gift_is_logged_with_the_gift() {
    let mut state = game();
    let cure = in_hand(&mut state, ALICE, CURE);
    add_mana(&mut state, ALICE, ManaType::White, CURE_MANA);

    cast_with(&mut state, cure, vec![], vec![FIRST_OPTIONAL_COST]);

    assert_eq!(
        log(&state).last().map(String::as_str),
        Some("Alice cast Dewdrop Cure with gift a card")
    );
}

// CR 702.175a: the log says that offspring was paid, and the line for the
// token says that it is a token copy.
#[test]
fn offspring_is_logged_with_the_cast_and_its_token_as_a_token_copy() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    in_library(&mut state, ALICE, &[BEARS, BEARS, BEARS, BEARS]);
    add_mana(
        &mut state,
        ALICE,
        ManaType::Blue,
        TRAINER_MANA_WITH_OFFSPRING,
    );

    cast_with(&mut state, trainer, vec![], vec![FIRST_OPTIONAL_COST]);
    assert_eq!(
        log(&state).last().map(String::as_str),
        Some("Alice cast Thundertrap Trainer with offspring")
    );
    settle(&mut state);

    assert_eq!(
        count_logged(&state, TRAINER_ENTERED),
        1,
        "{:?}",
        log(&state)
    );
    assert_eq!(count_logged(&state, TOKEN_ENTERED), 1, "{:?}", log(&state));
}

// CR 702.175a: without offspring the log has the cast and one entry.
#[test]
fn a_creature_cast_without_offspring_is_logged_without_it() {
    let mut state = game();
    let trainer = in_hand(&mut state, ALICE, TRAINER);
    in_library(&mut state, ALICE, &[BEARS, BEARS, BEARS, BEARS]);
    add_mana(
        &mut state,
        ALICE,
        ManaType::Blue,
        TRAINER_MANA_WITH_OFFSPRING,
    );

    cast_with(&mut state, trainer, vec![], vec![]);
    assert_eq!(
        log(&state).last().map(String::as_str),
        Some("Alice cast Thundertrap Trainer")
    );
    settle(&mut state);

    assert_eq!(count_logged(&state, TRAINER_ENTERED), 1);
    assert_eq!(count_logged(&state, TOKEN_ENTERED), 0);
}
