//! `completing_actions` names the engine actions a candidate logs when it
//! completes the action, up to their payment.

use mtg_engine::action::GameAction;
use mtg_engine::soak::{Deck, Matchup};
use serde_json::Value;

use crate::config::EnvConfig;
use crate::env::Env;
use crate::presets::preset_lists;
use crate::CandidateIndex;

const SEED: u64 = 11;
/// Enough decisions for casts with mana and targets in both decks.
const DECISIONS: usize = 150;

/// The action as JSON with its payment left out, which is the part the
/// environment may still change as it logs the action.
fn without_payment(action: &GameAction) -> Value {
    let mut action = action.clone();
    match &mut action {
        GameAction::CastSpell { request, .. } => request.payment = None,
        GameAction::ActivateAbility { payment, .. } => payment.clear(),
        _ => {}
    }
    serde_json::to_value(&action).expect("an engine action serializes")
}

#[test]
fn a_completing_candidate_logs_the_actions_it_names() {
    let mut env = Env::new(
        &preset_lists(Matchup {
            first: Deck::RubyStorm,
            second: Deck::EsperGoryos,
        }),
        SEED,
        &EnvConfig::default(),
    )
    .expect("the game starts");
    let (mut completing, mut building) = (0, 0);
    for decision in 0..DECISIONS {
        let Some(seat) = env.to_act() else {
            break;
        };
        let player = env.player_id(seat).to_owned();
        let candidates = env.legal(seat).candidates.len();
        for index in 0..candidates {
            let choice = CandidateIndex(u16::try_from(index).expect("few candidates"));
            let Some(actions) = env.completing_actions(seat, choice) else {
                building += 1;
                continue;
            };
            completing += 1;
            let mut next = env.clone();
            if next.step(seat, choice).is_err() {
                continue;
            }
            let logged: Vec<Value> = next.action_log()[env.action_log().len()..]
                .iter()
                .filter(|entry| entry.player_id == player)
                .take(actions.len())
                .map(|entry| without_payment(&entry.action.action))
                .collect();
            let named: Vec<Value> = actions.iter().map(without_payment).collect();
            assert_eq!(logged, named, "decision {decision}, candidate {index}");
        }
        let choice = CandidateIndex(u16::try_from(decision % candidates).expect("few candidates"));
        env.step(seat, choice).expect("a listed candidate steps");
    }
    assert!(completing > 0 && building > 0, "{completing} {building}");
}
