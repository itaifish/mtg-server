use crate::game::ability::AbilityEffect;
use crate::game::card::ObjectId;
use crate::game::effect::{target_requirements, TargetKind};
use crate::game::mana::{ManaCost, ManaProduction};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::actions::cast::cost_to_cast;
use super::actions::legality::{
    castable_ways, check_declare_attackers, check_declare_blockers, check_land_play,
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
        /// Empty for a modal spell, which asks for the targets of the
        /// modes its caster chooses (CR 601.2c).
        target_requirements: Vec<Vec<TargetKind>>,
        /// CR 601.2f: the total cost with X as zero, after the cost
        /// changes that apply now.
        mana_cost: ManaCost,
    },
    ActivateManaAbility {
        object_id: ObjectId,
        ability_index: usize,
        // TODO: also surface positive effects (e.g., Arena of Glory haste grant)
        mana_produced: Vec<ManaProduction>,
    },
    DeclareAttackers,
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
    actions.extend(land_plays(state, player_id));
    actions.extend(castable_spells(state, player_id));

    if check_declare_attackers(state, player_id).is_ok() {
        actions.push(LegalAction::DeclareAttackers);
    }

    actions
}

fn mana_abilities(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let mut actions = vec![];
    for &object_id in &state.battlefield {
        // CR 613: the abilities after continuous effects.
        let Some(card) = state.effective_card(object_id) else {
            continue;
        };
        let ability_count = card.activated_abilities(ZoneType::Battlefield).len();
        for ability_index in 0..ability_count {
            let Ok(ability) = check_mana_ability(state, player_id, object_id, ability_index) else {
                continue;
            };
            let AbilityEffect::AddMana(mana_produced) = ability.effect else {
                continue;
            };
            actions.push(LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced,
            });
        }
    }
    actions
}

fn land_plays(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    hand(state, player_id)
        .filter(|&object_id| check_land_play(state, player_id, object_id).is_ok())
        .map(|object_id| LegalAction::PlayLand { object_id })
        .collect()
}

/// The spells the player can start to cast, from every zone a card can be
/// cast from (CR 601.3).
/// CR 601.2c: a spell with a target that has no legal choice cannot be cast.
fn castable_spells(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    cast_candidates(state, player_id)
        .filter_map(|object_id| {
            let ways = castable_ways(state, player_id, object_id).ok()?;
            let definition = &state.objects.get(&object_id)?.definition;
            let target_requirements = match &definition.casting.modes {
                Some(_) => vec![],
                None => definition
                    .spell_effect
                    .as_ref()
                    .map(target_requirements)
                    .unwrap_or_default(),
            };
            let has_targets = target_requirements
                .iter()
                .all(|kinds| !legal_targets(state, player_id, kinds).is_empty());
            let mana_cost = cost_to_cast(state, player_id, object_id, *ways.first()?)?;
            has_targets.then_some(LegalAction::CastSpell {
                object_id,
                target_requirements,
                mana_cost,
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

/// The cards in the player's hand and graveyard, and the cards in exile.
/// `castable_ways` says which of them the player can cast.
fn cast_candidates<'a>(
    state: &'a GameState,
    player_id: &str,
) -> impl Iterator<Item = ObjectId> + 'a {
    let graveyard = state
        .player_zones
        .get(player_id)
        .into_iter()
        .flat_map(|zones| zones.graveyard.iter().copied());
    hand(state, player_id)
        .chain(graveyard)
        .chain(state.exile.iter().copied())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_casting;
#[cfg(test)]
mod tests_legality;
#[cfg(test)]
mod tests_pending_choice;
