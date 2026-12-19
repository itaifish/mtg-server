use serde_json::Value;

use super::tests_affinity_support::is_on_battlefield;
use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_rakdos_support::settle;
use super::tests_support::{game, go_to_end_step, in_library, permanent, resolve, ALICE};
use crate::game::card::ObjectId;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::effect::toolbox::{ToolboxEffect, ToolboxStep};
use crate::game::state::{AnswerContinuation, GameState};

const RITUAL: &str = "Birthing Ritual";
const WOLF: &str = "Young Wolf";
const SAMWISE: &str = "Samwise Gamgee";
const FOREST: &str = "Forest";
const RITUAL_PUT: &str = "RitualPut";
/// The answer a build before the ritual showed its looked-at cards wrote
/// while it waited on the put decision.
const STORED_ANSWER: &str = r#"{"Toolbox":"RitualPut"}"#;
const STORED_EFFECT: &str = r#"{"Answered":{"step":"RitualPut","chosen":[]}}"#;

/// Alice's Birthing Ritual waits on the creature card to put, after she
/// sacrificed Young Wolf. Returns the Samwise Gamgee she can put.
fn paused_at_the_put(state: &mut GameState) -> ObjectId {
    permanent(state, ALICE, RITUAL);
    let wolf = permanent(state, ALICE, WOLF);
    let cards = in_library(state, ALICE, &[FOREST, SAMWISE, FOREST]);
    go_to_end_step(state);
    resolve(state);
    choose_objects(state, ALICE, &[wolf]);
    cards[1]
}

/// Writes every `{"RitualPut": {...}}` in the row as the unit variant.
fn as_older_build_row(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if map.len() == 1 && map.contains_key(RITUAL_PUT) {
                *value = Value::String(RITUAL_PUT.into());
                return;
            }
            map.values_mut().for_each(as_older_build_row);
        }
        Value::Array(items) => items.iter_mut().for_each(as_older_build_row),
        _ => {}
    }
}

fn waiting_step(state: &GameState) -> &ToolboxStep {
    match &state
        .pending_decision
        .as_ref()
        .expect("a decision")
        .continuation
        .answer
    {
        AnswerContinuation::Extended(ExtendedAnswer::Toolbox(step)) => step,
        other => panic!("expected a toolbox answer, got {other:?}"),
    }
}

#[test]
fn an_older_row_paused_at_the_ritual_put_loads_and_plays_on() {
    let mut state = game();
    let samwise = paused_at_the_put(&mut state);
    let mut row = serde_json::to_value(&state).unwrap();
    as_older_build_row(&mut row);
    assert!(row.to_string().contains(&format!("\"{RITUAL_PUT}\"")));

    let mut loaded: GameState = serde_json::from_value(row).unwrap();

    assert_eq!(
        waiting_step(&loaded),
        &ToolboxStep::RitualPut { looked: vec![] }
    );
    assert!(legal_objects(&loaded).contains(&samwise));
    choose_objects(&mut loaded, ALICE, &[samwise]);
    settle(&mut loaded);
    assert!(is_on_battlefield(&loaded, samwise));
}

#[test]
fn a_current_row_paused_at_the_ritual_put_keeps_the_looked_at_cards() {
    let mut state = game();
    paused_at_the_put(&mut state);
    let row = serde_json::to_value(&state).unwrap();

    let loaded: GameState = serde_json::from_value(row).unwrap();

    assert_eq!(waiting_step(&loaded), waiting_step(&state));
    assert!(matches!(
        waiting_step(&loaded),
        ToolboxStep::RitualPut { looked } if !looked.is_empty()
    ));
}

#[test]
fn the_older_unit_ritual_put_loads_as_an_answer_and_as_an_effect() {
    let answer: ExtendedAnswer = serde_json::from_str(STORED_ANSWER).unwrap();
    let effect: ToolboxEffect = serde_json::from_str(STORED_EFFECT).unwrap();

    assert!(matches!(
        answer,
        ExtendedAnswer::Toolbox(ToolboxStep::RitualPut { looked }) if looked.is_empty()
    ));
    assert!(matches!(
        effect,
        ToolboxEffect::Answered {
            step: ToolboxStep::RitualPut { looked },
            ..
        } if looked.is_empty()
    ));
}
