use crate::game::ability::{all_activated, AbilityCost};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::{target_requirements, TargetKind};
use crate::game::mana::ManaProduction;
use crate::game::state::{AttackTarget, GameState};
use crate::game::zone::ZoneType;

use super::actions::activate::{
    abilities_in, ability_controller, ability_description, can_pay_costs, mana_costs,
    mana_produced, target_kinds,
};
use super::actions::legality::{
    check_castable, check_declare_attackers, check_declare_blockers, check_land_play,
    check_mana_ability, check_priority, legal_targets,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegalAction {
    PassPriority,
    PlayLand {
        object_id: ObjectId,
    },
    CastSpell {
        object_id: ObjectId,
        target_requirements: Vec<Vec<TargetKind>>,
        mana_cost_symbols: Vec<String>,
    },
    ActivateManaAbility {
        object_id: ObjectId,
        ability_index: usize,
        // TODO: also surface positive effects (e.g., Arena of Glory haste grant)
        mana_produced: Vec<ManaProduction>,
    },
    ActivateAbility {
        object_id: ObjectId,
        ability_index: usize,
        target_requirements: Vec<Vec<TargetKind>>,
        mana_cost_symbols: Vec<String>,
        costs: Vec<AbilityCost>,
        description: String,
    },
    DeclareAttackers {
        attack_targets: Vec<AttackTarget>,
    },
    DeclareBlockers,
    MakeChoice,
    Concede,
}

/// The actions the player can take now. Each one passes the check that the
/// action handler runs. While the game waits on a choice, the only action is
/// a concession, and the player who has to answer reads the choice from the
/// game state.
pub fn for_player(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let mut actions = vec![LegalAction::Concede];

    if let Some(decision) = &state.pending_decision {
        if decision.player_id == player_id {
            actions.push(LegalAction::MakeChoice);
        }
        return actions;
    }

    if check_declare_blockers(state, player_id).is_ok() {
        actions.push(LegalAction::DeclareBlockers);
    }

    if check_priority(state, player_id).is_err() {
        return actions;
    }
    actions.push(LegalAction::PassPriority);

    actions.extend(mana_abilities(state, player_id));
    actions.extend(activated_abilities(state, player_id));
    actions.extend(land_plays(state, player_id));
    actions.extend(castable_spells(state, player_id));

    if check_declare_attackers(state, player_id).is_ok() {
        actions.push(LegalAction::DeclareAttackers {
            attack_targets: attack_targets(state, player_id),
        });
    }

    actions
}

fn mana_abilities(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let mut actions = vec![];
    for &object_id in &state.battlefield {
        let Some(card) = state.objects.get(&object_id) else {
            continue;
        };
        let ability_count = all_activated(&card.definition, ZoneType::Battlefield).len();
        for ability_index in 0..ability_count {
            let Ok(ability) = check_mana_ability(state, player_id, object_id, ability_index) else {
                continue;
            };
            let produced = mana_produced(state, player_id, object_id, &ability.effect);
            if produced.is_empty() {
                continue;
            }
            actions.push(LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced: produced,
            });
        }
    }
    actions
}

/// CR 602.2: every non-mana activated ability whose costs and targets can
/// be paid. The index counts every activated ability of the object in its
/// zone, including the ones that are not legal right now.
fn activated_abilities(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let mut actions = vec![];
    let object_ids: Vec<ObjectId> = state
        .objects
        .keys()
        .copied()
        .filter(|object_id| ability_controller(state, *object_id).as_deref() == Some(player_id))
        .collect();
    for object_id in object_ids {
        let Some((zone, _)) = state.find_zone(object_id) else {
            continue;
        };
        let Some(card) = state.objects.get(&object_id) else {
            continue;
        };
        let ability_count = abilities_in(&card.definition, zone).len();
        for ability_index in 0..ability_count {
            let Ok((_, ability)) =
                super::actions::activate::ability_at(state, object_id, ability_index)
            else {
                continue;
            };
            if ability.is_mana_ability
                || super::actions::activate::check_activation_public(
                    state, player_id, object_id, &ability,
                )
                .is_err()
                || can_pay_costs(state, player_id, object_id, &ability.costs).is_err()
            {
                continue;
            }
            let requirements = target_kinds(&ability.effect);
            if requirements
                .iter()
                .any(|kinds| legal_targets(state, player_id, kinds).is_empty())
            {
                continue;
            }
            let mana_cost_symbols = mana_costs(&ability.costs)
                .iter()
                .flat_map(|cost| cost.symbol_strings())
                .collect();
            actions.push(LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements: requirements,
                mana_cost_symbols,
                costs: ability.costs.clone(),
                description: ability_description(&ability),
            });
        }
    }
    actions
}

/// CR 508.1b: every player, planeswalker and battle a creature can attack.
pub(crate) fn attack_targets(state: &GameState, player_id: &str) -> Vec<AttackTarget> {
    let mut targets: Vec<AttackTarget> = state
        .living_turn_order
        .iter()
        .filter(|id| id.as_str() != player_id)
        .cloned()
        .map(AttackTarget::Player)
        .collect();
    for object_id in &state.battlefield {
        let Some(card) = state.objects.get(object_id) else {
            continue;
        };
        if card.controller() == player_id {
            continue;
        }
        let effective = state.effective_card(*object_id);
        let is_planeswalker = effective
            .as_ref()
            .is_some_and(|card| card.card_types.contains(&CardType::Planeswalker));
        if is_planeswalker {
            targets.push(AttackTarget::Planeswalker(*object_id));
        }
    }
    targets
}

fn land_plays(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    hand(state, player_id)
        .filter(|&object_id| check_land_play(state, player_id, object_id).is_ok())
        .map(|object_id| LegalAction::PlayLand { object_id })
        .collect()
}

/// CR 601.2c: a spell with a target that has no legal choice cannot be cast.
fn castable_spells(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    hand(state, player_id)
        .filter_map(|object_id| {
            let (card, mana_cost) = check_castable(state, player_id, object_id).ok()?;
            let target_requirements = card
                .definition
                .spell_effect
                .as_ref()
                .map(target_requirements)
                .unwrap_or_default();
            let has_targets = target_requirements
                .iter()
                .all(|kinds| !legal_targets(state, player_id, kinds).is_empty());
            has_targets.then(|| LegalAction::CastSpell {
                object_id,
                target_requirements,
                mana_cost_symbols: mana_cost
                    .symbols
                    .iter()
                    .map(|symbol| format!("{symbol:?}"))
                    .collect(),
            })
        })
        .collect()
}

fn hand<'a>(state: &'a GameState, player_id: &str) -> impl Iterator<Item = ObjectId> + 'a {
    state
        .player_zones
        .get(player_id)
        .into_iter()
        .flat_map(|zones| zones.hand.iter().copied())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_legality;
#[cfg(test)]
mod tests_pending_choice;
