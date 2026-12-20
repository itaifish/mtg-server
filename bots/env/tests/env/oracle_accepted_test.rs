use mtg_bots_contract::view::{DecisionPoint, Ref};
use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::{for_player, LegalAction, TargetRequirement};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::stack::{SpellTarget, StackEntryKind};
use mtg_engine::game::state::{DecisionAnswer, DecisionKind as EngineKind, GameState};
use mtg_env::fuzz::play_random;
use mtg_env::{preset_lists, Env, EnvConfig, Matchup, Seat};

use crate::corpus::{experiment, games, smoke};

/// The most cast choices the engine attempt answers before it gives up.
const MOST_ANSWERS: usize = 32;

/// A different legal target for each required slot, the first that fits.
fn first_targets(
    requirements: &[TargetRequirement],
    fewest: Option<usize>,
) -> Option<Vec<SpellTarget>> {
    let required = fewest.unwrap_or(requirements.len()).min(requirements.len());
    let mut chosen: Vec<SpellTarget> = vec![];
    for requirement in &requirements[..required] {
        let target = requirement
            .legal_targets
            .iter()
            .find(|target| !chosen.contains(target))?;
        chosen.push(target.clone());
    }
    Some(chosen)
}

/// The smallest answer the engine's question allows.
fn smallest_answer(kind: &EngineKind) -> DecisionAnswer {
    match kind {
        EngineKind::YesNo => DecisionAnswer::YesNo(true),
        EngineKind::ChooseNumber { min, .. } => DecisionAnswer::Number(*min),
        EngineKind::ChooseMode { min, .. } => DecisionAnswer::Modes((0..(*min).max(1)).collect()),
        EngineKind::ChooseObjects { min, legal, .. } => {
            DecisionAnswer::Objects(legal.iter().take(*min as usize).cloned().collect())
        }
        EngineKind::OrderObjects { objects } => DecisionAnswer::Order(objects.clone()),
    }
}

fn on_stack(state: &GameState, object: ObjectId) -> bool {
    state.stack.entries().iter().any(
        |entry| matches!(entry.kind, StackEntryKind::Spell { object_id } if object_id == object),
    )
}

/// Whether the engine puts the spell on the stack when it chooses the mana
/// abilities itself and every choice of the cast takes its smallest answer.
fn engine_casts(
    state: &GameState,
    player: &str,
    object: ObjectId,
    targets: Vec<SpellTarget>,
) -> bool {
    let mut copy = state.clone();
    let request = CastRequest {
        object_id: object,
        targets: Some(targets),
        asked: true,
        ..CastRequest::default()
    };
    let cast = GameAction::CastSpell {
        request: Box::new(request),
        hold_priority: true,
    };
    if cast.apply(&mut copy, player).is_err() {
        return false;
    }
    for _ in 0..MOST_ANSWERS {
        if on_stack(&copy, object) {
            return true;
        }
        let Some(decision) = copy
            .pending_decision
            .as_ref()
            .filter(|decision| decision.player_id == player)
        else {
            return false;
        };
        let answer = GameAction::MakeChoice {
            answer: smallest_answer(&decision.kind),
        };
        if answer.apply(&mut copy, player).is_err() {
            return false;
        }
    }
    on_stack(&copy, object)
}

/// The actions the engine accepts at this priority point, each as the
/// candidate kind, the object and the ability that start it.
fn accepted(state: &GameState, player: &str) -> Vec<(CandKind, ObjectId, Option<u16>)> {
    let mut found = vec![];
    for action in for_player(state, player) {
        match action {
            LegalAction::PlayLand { object_id } => {
                let mut copy = state.clone();
                if (GameAction::PlayLand { object_id })
                    .apply(&mut copy, player)
                    .is_ok()
                {
                    found.push((CandKind::PlayLand, object_id, None));
                }
            }
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                fewest_targets,
                ..
            } => {
                let Some(targets) = first_targets(&target_requirements, fewest_targets) else {
                    continue;
                };
                if engine_casts(state, player, object_id, targets) {
                    found.push((CandKind::CastSpell, object_id, None));
                }
            }
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                fewest_targets,
                mana_cost_symbols,
                ..
            } if mana_cost_symbols.is_empty() => {
                let Some(targets) = first_targets(&target_requirements, fewest_targets) else {
                    continue;
                };
                let activation = GameAction::ActivateAbility {
                    object_id,
                    ability_index,
                    targets,
                    payment: vec![],
                    hold_priority: true,
                };
                let mut copy = state.clone();
                if activation.apply(&mut copy, player).is_ok() {
                    found.push((
                        CandKind::ActivateAbility,
                        object_id,
                        u16::try_from(ability_index).ok(),
                    ));
                }
            }
            _ => {}
        }
    }
    found
}

fn lists(
    env: &Env,
    seat: Seat,
    point: &DecisionPoint,
    (kind, object, ability): (CandKind, ObjectId, Option<u16>),
) -> bool {
    let Some(handle) = env.handle_of(seat, object) else {
        return false;
    };
    point.candidates.iter().any(|candidate| {
        candidate.kind == kind
            && candidate.refs[0] == Some(Ref::Object(handle))
            && (ability.is_none() || candidate.values.ability == ability)
    })
}

/// At every priority point of the corpus games, each play, cast and
/// activation the engine accepts is a listed candidate. Activations with a
/// mana cost are left out: the engine takes their mana only as an explicit
/// payment, so the attempt here cannot build one without the oracle.
fn unlisted_accepted_actions(matchups: Vec<Matchup>) -> Vec<String> {
    let config = EnvConfig::default();
    let mut missing = vec![];
    let mut checked = 0;
    for matchup in matchups {
        for seed in 0..games(1) {
            let mut step = 0u64;
            let _ = play_random(&preset_lists(matchup), seed, &config, |env| {
                step += 1;
                let seat = env.to_act().expect("a seat acts");
                let point = env.legal(seat);
                if env.in_action() || point.kind != DecisionKind::PriorityAction {
                    return;
                }
                for action in accepted(env.state(), env.player_id(seat)) {
                    checked += 1;
                    if !lists(env, seat, point, action) {
                        let name = &env.state().objects[&action.1].definition.name;
                        missing.push(format!("{matchup:?} seed {seed} step {step}: {:?} {name} is accepted and not listed", action.0));
                    }
                }
            });
        }
    }
    assert!(checked > 0);
    missing
}

#[test]
fn accepted_actions_of_the_experiment_decks_are_listed() {
    let missing = unlisted_accepted_actions(experiment());
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn accepted_actions_of_the_smoke_decks_are_reported() {
    for line in unlisted_accepted_actions(smoke()) {
        println!("{line}");
    }
}
