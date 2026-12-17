use std::collections::BTreeSet;

use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::legality::legal_targets_from;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, choose_trigger_targets,
    pass_priority, play_land, resolve_choice, ActionError,
};
use crate::engine::legal_actions::{for_player, target_kinds_of, LegalAction};
use crate::engine::triggers::is_target_decision;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::effect::TargetKind;
use crate::game::mana::{Color, ManaCost, ManaProduction, ManaSymbol, ManaType};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState, GameStatus,
    PendingDecision,
};

/// One decision can open the next (a cast that asks for modes, then for
/// targets), so this only stops a chain that makes no progress.
const MAX_CHAINED_DECISIONS: usize = 50;
const DECLINE_OPTIONAL_EFFECTS: bool = false;
/// Far more driver steps than a 40-turn game takes, so a game that stops
/// making progress fails instead of hanging.
const MAX_STEPS: u32 = 20_000;

/// How a game driven by `play_greedy_game` ended.
#[derive(Debug)]
pub(super) struct GreedyOutcome {
    pub(super) turns: u32,
    pub(super) spells_cast: u32,
    pub(super) attacks: u32,
}

/// Plays both sides of a game with one simple policy until it ends or
/// `turn_cap` turns have started. In a main phase with an empty stack the
/// active player plays a land, activates a loyalty ability, and casts every
/// spell the untapped mana sources can pay for. Every creature that can attack
/// attacks a player, no creature blocks, and every decision gets the first
/// answer that the engine accepts. An action is tried on a copy of the game
/// first, so the driver only applies actions that succeed.
pub(super) fn play_greedy_game(state: &mut GameState, turn_cap: u32) -> GreedyOutcome {
    let mut outcome = GreedyOutcome {
        turns: state.turn_number,
        spells_cast: 0,
        attacks: 0,
    };
    let mut loyalty_used: BTreeSet<(u32, ObjectId)> = BTreeSet::new();
    let mut steps = 0;
    while state.status != GameStatus::Finished && state.turn_number <= turn_cap {
        steps += 1;
        assert!(
            steps < MAX_STEPS,
            "the game stopped making progress: turn {} phase {:?} priority {} stack {} pending {:?}",
            state.turn_number,
            state.phase,
            state.priority_player().id,
            state.stack.len(),
            state.pending_decision.as_ref().map(|decision| &decision.kind)
        );
        outcome.turns = state.turn_number;
        settle_decisions(state).unwrap_or_else(|error| {
            panic!(
                "turn {}: no answer was accepted: {error:?}",
                state.turn_number
            )
        });
        if state.status == GameStatus::Finished {
            break;
        }
        if declare_no_blocks(state) {
            continue;
        }
        let player = state.priority_player().id.clone();
        let is_active = state.active_player().id == player;
        if is_active && is_main_phase(state) && state.stack.is_empty() {
            if play_a_land(state, &player) || activate_loyalty(state, &player, &mut loyalty_used) {
                continue;
            }
            if cast_a_spell(state, &player) {
                outcome.spells_cast += 1;
                continue;
            }
        }
        if is_active
            && state.phase == Phase::Combat(CombatStep::DeclareAttackers)
            && state.combat.is_none()
        {
            if attack_with_everything(state, &player) {
                outcome.attacks += 1;
            }
            continue;
        }
        pass_priority(state, &player).unwrap_or_else(|error| {
            panic!(
                "turn {} phase {:?}: {player} could not pass: {error:?}",
                state.turn_number, state.phase
            )
        });
    }
    outcome
}

fn is_main_phase(state: &GameState) -> bool {
    matches!(state.phase, Phase::PrecombatMain | Phase::PostcombatMain)
}

/// Runs `action` on a copy of the game and keeps the copy only if the action
/// and every decision it opens succeed.
fn try_action(
    state: &mut GameState,
    action: impl FnOnce(&mut GameState) -> Result<(), ActionError>,
) -> bool {
    try_action_until(state, action, |_| true)
}

/// As `try_action`, and the copy must also pass `done`. A cast can succeed
/// and still put the card back when a decision on the way cancels it.
fn try_action_until(
    state: &mut GameState,
    action: impl FnOnce(&mut GameState) -> Result<(), ActionError>,
    done: impl FnOnce(&GameState) -> bool,
) -> bool {
    let mut trial = state.clone();
    if action(&mut trial).is_err() || settle_decisions(&mut trial).is_err() || !done(&trial) {
        return false;
    }
    *state = trial;
    true
}

fn settle_decisions(state: &mut GameState) -> Result<(), ActionError> {
    for _ in 0..MAX_CHAINED_DECISIONS {
        let Some(decision) = state.pending_decision.clone() else {
            return Ok(());
        };
        answer(state, &decision)?;
    }
    Err(ActionError::Illegal("decisions kept opening".into()))
}

fn answer(state: &mut GameState, decision: &PendingDecision) -> Result<(), ActionError> {
    let player = decision.player_id.clone();
    match &decision.kind {
        DecisionKind::ChooseObjects {
            min,
            legal,
            allow_repeats,
            ..
        } => {
            let ordered = opponents_first(state, &player, legal);
            let count = usize::try_from(*min).unwrap_or(usize::MAX);
            let picks: Vec<SpellTarget> = if *allow_repeats {
                ordered
                    .first()
                    .cloned()
                    .into_iter()
                    .cycle()
                    .take(count)
                    .collect()
            } else {
                ordered.into_iter().take(count).collect()
            };
            if is_target_decision(decision) {
                choose_trigger_targets(state, &player, picks)
            } else {
                resolve_choice(state, &player, DecisionAnswer::Objects(picks))
            }
        }
        DecisionKind::YesNo => resolve_choice(state, &player, DECLINE_OPTIONAL_EFFECTS),
        DecisionKind::ChooseNumber { min, .. } => {
            resolve_choice(state, &player, DecisionAnswer::Number(*min))
        }
        DecisionKind::ChooseMode { min, .. } => {
            resolve_choice(state, &player, DecisionAnswer::Modes((0..*min).collect()))
        }
        DecisionKind::OrderObjects { objects } => {
            resolve_choice(state, &player, DecisionAnswer::Order(objects.clone()))
        }
    }
}

/// The targets that hurt the opponent come first: the opponent, then the
/// opponent's objects, then the rest in the engine's order.
fn opponents_first(state: &GameState, player: &str, legal: &[SpellTarget]) -> Vec<SpellTarget> {
    let mut ordered = legal.to_vec();
    ordered.sort_by_key(|target| match target {
        SpellTarget::Player(id) if id != player => 0,
        SpellTarget::Object(id)
            if state
                .objects
                .get(id)
                .is_some_and(|card| card.controller() != player) =>
        {
            1
        }
        _ => 2,
    });
    ordered
}

fn declare_no_blocks(state: &mut GameState) -> bool {
    let Some(combat) = &state.combat else {
        return false;
    };
    if state.phase != Phase::Combat(CombatStep::DeclareBlockers) || combat.attackers.is_empty() {
        return false;
    }
    let defenders: Vec<String> = state
        .living_turn_order
        .iter()
        .filter(|id| **id != state.active_player().id)
        .cloned()
        .collect();
    defenders
        .iter()
        .any(|defender| try_action(state, |trial| declare_blockers(trial, defender, vec![])))
}

fn play_a_land(state: &mut GameState, player: &str) -> bool {
    for_player(state, player)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::PlayLand { object_id } => Some(object_id),
            _ => None,
        })
        .any(|land| try_action(state, |trial| play_land(trial, player, land)))
}

fn activate_loyalty(
    state: &mut GameState,
    player: &str,
    used: &mut BTreeSet<(u32, ObjectId)>,
) -> bool {
    let turn = state.turn_number;
    let abilities: Vec<(ObjectId, usize, Vec<Vec<TargetKind>>)> = for_player(state, player)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                ..
            } => Some((
                object_id,
                ability_index,
                target_kinds_of(&target_requirements),
            )),
            _ => None,
        })
        .filter(|(object_id, _, _)| is_planeswalker(state, *object_id))
        .filter(|(object_id, _, _)| !used.contains(&(turn, *object_id)))
        .collect();
    for (object_id, ability_index, requirements) in abilities {
        let targets = choose_targets(state, player, object_id, &requirements);
        if try_action(state, |trial| {
            activate_ability(trial, player, object_id, ability_index, targets, &[])
        }) {
            used.insert((turn, object_id));
            return true;
        }
    }
    false
}

fn is_planeswalker(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Planeswalker))
}

fn choose_targets(
    state: &GameState,
    player: &str,
    source: ObjectId,
    requirements: &[Vec<TargetKind>],
) -> Vec<SpellTarget> {
    requirements
        .iter()
        .filter_map(|kinds| {
            let legal = legal_targets_from(state, player, Some(source), kinds);
            opponents_first(state, player, &legal).into_iter().next()
        })
        .collect()
}

fn cast_a_spell(state: &mut GameState, player: &str) -> bool {
    let actions = for_player(state, player);
    let sources = mana_sources(&actions);
    let spells: Vec<(ObjectId, Vec<Vec<TargetKind>>, ManaCost)> = actions
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                mana_cost,
                ..
            } => Some((object_id, target_kinds_of(&target_requirements), mana_cost)),
            _ => None,
        })
        .collect();
    for (object_id, requirements, cost) in spells {
        let targets = choose_targets(state, player, object_id, &requirements);
        if targets.len() != requirements.len() {
            continue;
        }
        let taps = tapping_order(&sources, &cost);
        for count in 0..=taps.len() {
            let tapped = &taps[..count];
            let request = CastRequest {
                object_id,
                targets: Some(targets.clone()),
                ..Default::default()
            };
            let cast = try_action_until(
                state,
                |trial| {
                    for (source, index) in tapped {
                        activate_mana_ability(trial, player, *source, *index)?;
                    }
                    cast_spell_with(trial, player, request)
                },
                |trial| !trial.player_zones[player].hand.contains(&object_id),
            );
            if cast {
                return true;
            }
        }
    }
    false
}

struct ManaSource {
    object_id: ObjectId,
    ability_index: usize,
    produced: Vec<ManaProduction>,
}

fn mana_sources(actions: &[LegalAction]) -> Vec<ManaSource> {
    actions
        .iter()
        .filter_map(|action| match action {
            LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced,
                ..
            } if mana_produced
                .iter()
                .all(|production| production.restriction.is_none()) =>
            {
                Some(ManaSource {
                    object_id: *object_id,
                    ability_index: *ability_index,
                    produced: mana_produced.clone(),
                })
            }
            _ => None,
        })
        .collect()
}

/// The sources to tap, one ability per object: first a source for each
/// colored or colorless symbol, then every other source in the engine's order.
fn tapping_order(sources: &[ManaSource], cost: &ManaCost) -> Vec<(ObjectId, usize)> {
    let mut order: Vec<(ObjectId, usize)> = vec![];
    let mut used: BTreeSet<ObjectId> = BTreeSet::new();
    for needed in cost.symbols.iter().filter_map(symbol_mana_type) {
        let source = sources.iter().find(|source| {
            !used.contains(&source.object_id)
                && source
                    .produced
                    .iter()
                    .any(|production| production.mana_type == needed)
        });
        if let Some(source) = source {
            used.insert(source.object_id);
            order.push((source.object_id, source.ability_index));
        }
    }
    for source in sources {
        if used.insert(source.object_id) {
            order.push((source.object_id, source.ability_index));
        }
    }
    order
}

fn symbol_mana_type(symbol: &ManaSymbol) -> Option<ManaType> {
    match symbol {
        ManaSymbol::Colored(color)
        | ManaSymbol::Phyrexian(color)
        | ManaSymbol::MonocoloredHybrid(color)
        | ManaSymbol::Hybrid(color, _)
        | ManaSymbol::HybridPhyrexian(color, _) => Some(ManaType::from(*color)),
        ManaSymbol::Colorless | ManaSymbol::ColorlessHybrid(_) => Some(ManaType::Colorless),
        ManaSymbol::Generic(_) | ManaSymbol::Snow | ManaSymbol::X => None,
    }
}

fn attack_with_everything(state: &mut GameState, player: &str) -> bool {
    let Some(defender) = state
        .living_turn_order
        .iter()
        .find(|id| *id != player)
        .cloned()
    else {
        return false;
    };
    let creatures: Vec<ObjectId> = state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            state.objects[id].controller() == player
                && state
                    .effective_card(*id)
                    .is_some_and(|card| card.card_types.contains(&CardType::Creature))
        })
        .collect();
    let attack = |object_id| AttackerInfo {
        object_id,
        target: AttackTarget::Player(defender.clone()),
    };
    let attackers: Vec<AttackerInfo> = creatures
        .into_iter()
        .filter(|id| {
            let mut trial = state.clone();
            declare_attackers(&mut trial, player, vec![attack(*id)]).is_ok()
        })
        .map(attack)
        .collect();
    let attacked = !attackers.is_empty();
    if !try_action(state, |trial| declare_attackers(trial, player, attackers)) {
        assert!(
            try_action(state, |trial| declare_attackers(trial, player, vec![])),
            "{player} could not declare an empty attack"
        );
        return false;
    }
    attacked
}

#[test]
fn colored_symbols_name_the_mana_type_that_pays_them() {
    assert_eq!(
        symbol_mana_type(&ManaSymbol::Colored(Color::Red)),
        Some(ManaType::Red)
    );
    assert_eq!(
        symbol_mana_type(&ManaSymbol::Colorless),
        Some(ManaType::Colorless)
    );
    assert_eq!(symbol_mana_type(&ManaSymbol::Generic(2)), None);
}
