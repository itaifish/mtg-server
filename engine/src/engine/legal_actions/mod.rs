use crate::game::ability::AbilityCost;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::while_frozen;
use crate::game::effect::extended::bind_x_in_kinds;
use crate::game::effect::{target_requirements, TargetKind};
use crate::game::mana::{ManaCost, ManaProduction};
use crate::game::stack::SpellTarget;
use crate::game::state::{AttackTarget, GameState};
use crate::game::zone::ZoneType;

use super::actions::ability_cost::mana_costs;
use super::actions::activate::{
    ability_at, ability_controller, ability_description, check_activation, mana_produced,
    target_kinds,
};
use super::actions::combat::{block_options, legal_attackers, must_declare_attackers};
use super::actions::concede::check_concede;
use super::actions::legality::{
    bestow_target_kinds, castable_ways, check_declare_attackers, check_declare_blockers,
    check_land_play, check_mana_ability, check_priority, fewest_ability_targets,
    fewest_effect_targets, is_bestow, legal_targets_from, target_choices, XCost,
};
use super::actions::mana_ability_sacrifice_candidates;
use super::actions::pregame::revealable_opening_hand_cards;

mod ability_costs;
mod costs;

pub use super::actions::combat::BlockOption;
pub use super::actions::legality::RelatedTargets;
use ability_costs::can_pay_besides_mana;
use costs::{alternative_costs, listed_cost};
pub use costs::{AlternativeWayCost, TargetedCost};

/// CR 601.2c: one target of a spell or ability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetRequirement {
    pub kinds: Vec<TargetKind>,
    /// CR 115.1: every player and object that the player can choose for
    /// this target now. The action handler accepts each of them. For a
    /// target with `relation`, it accepts each with the earlier target
    /// that `relation` lists it for.
    pub legal_targets: Vec<SpellTarget>,
    /// CR 115.1: the choices for a target that an earlier target
    /// restricts, such as "target creature that player controls".
    pub relation: Option<RelatedTargets>,
}

impl TargetRequirement {
    fn new(
        state: &GameState,
        player_id: &str,
        source_id: ObjectId,
        kinds: Vec<TargetKind>,
    ) -> Self {
        let legal_targets = legal_targets_from(state, player_id, Some(source_id), &kinds);
        Self {
            kinds,
            legal_targets,
            relation: None,
        }
    }

    /// CR 601.2c: the requirements of a spell or ability with these
    /// targets, of which it takes at least `fewest`.
    fn each(
        state: &GameState,
        (player_id, source_id): (&str, ObjectId),
        requirements: Vec<Vec<TargetKind>>,
        fewest: Option<usize>,
    ) -> Vec<Self> {
        let choices = target_choices(state, (player_id, Some(source_id)), &requirements, fewest);
        requirements
            .into_iter()
            .zip(choices)
            .map(|(kinds, choices)| Self {
                kinds,
                legal_targets: choices.legal,
                relation: choices.relation,
            })
            .collect()
    }
}

/// The kinds of each target, in order.
#[cfg(any(test, feature = "soak"))]
pub fn target_kinds_of(requirements: &[TargetRequirement]) -> Vec<Vec<TargetKind>> {
    requirements
        .iter()
        .map(|requirement| requirement.kinds.clone())
        .collect()
}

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
        target_requirements: Vec<TargetRequirement>,
        /// CR 601.2c: the fewest of `target_requirements` the caster must
        /// choose. `None` when every target is required.
        fewest_targets: Option<usize>,
        /// CR 601.2f: the total cost with X as zero, after the cost
        /// changes that apply now. A cost that is lower for some targets is
        /// listed lower only when every choice of targets pays it.
        mana_cost: ManaCost,
        /// The lower cost when only some of the legal targets give it.
        targeted_cost: Option<TargetedCost>,
        /// CR 702.103a: the one target of the spell cast with bestow.
        /// `None` when the player can't cast the card with bestow now.
        bestow_target: Option<TargetRequirement>,
        /// CR 118.9: the alternative costs the card can be cast for now.
        alternative_costs: Vec<AlternativeWayCost>,
    },
    ActivateManaAbility {
        object_id: ObjectId,
        ability_index: usize,
        // TODO: also surface positive effects (e.g., Arena of Glory haste grant)
        mana_produced: Vec<ManaProduction>,
        /// CR 602.1a: the activation cost, so a client can tell a source
        /// that spends another permanent, such as Gilded Goose.
        costs: Vec<AbilityCost>,
        /// CR 602.2b, 601.2h: the permanents the player may sacrifice to
        /// pay the costs. Empty when no cost sacrifices a permanent the
        /// player chooses.
        sacrifice_candidates: Vec<ObjectId>,
    },
    ActivateAbility {
        object_id: ObjectId,
        ability_index: usize,
        target_requirements: Vec<TargetRequirement>,
        /// CR 601.2c, 602.2b: the fewest of `target_requirements` the
        /// player must choose. `None` when every target is required.
        fewest_targets: Option<usize>,
        mana_cost_symbols: Vec<String>,
        costs: Vec<AbilityCost>,
        description: String,
    },
    DeclareAttackers {
        attack_targets: Vec<AttackTarget>,
        /// CR 508.1a: every creature that the player can declare as an
        /// attacker now. The action handler accepts each set of them that
        /// has the creatures that must attack (CR 508.1d).
        attackers: Vec<ObjectId>,
    },
    DeclareBlockers {
        /// CR 509.1a, 509.1b: one entry for each creature that attacks the
        /// player, with the creatures that may block it.
        options: Vec<BlockOption>,
    },
    MakeChoice,
    Concede,
    /// CR 103.6: a card of the opening hand that the player may reveal, or
    /// begin the game with on the battlefield, before the first turn.
    RevealOpeningHand {
        object_id: ObjectId,
    },
}

/// The actions the player can take now. Each one passes the check that the
/// action handler runs. While the game waits on a choice, the only action is
/// a concession, and the player who has to answer reads the choice from the
/// game state.
pub fn for_player(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    while_frozen(state, || listed_for(state, player_id))
}

fn listed_for(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    if check_concede(state, player_id).is_err() {
        return vec![];
    }
    let mut actions = vec![LegalAction::Concede];

    if let Some(decision) = &state.pending_decision {
        if decision.player_id == player_id {
            actions.push(LegalAction::MakeChoice);
        }
        return actions;
    }

    // CR 103.6: these actions need no priority.
    actions.extend(
        revealable_opening_hand_cards(state, player_id)
            .into_iter()
            .map(|object_id| LegalAction::RevealOpeningHand { object_id }),
    );

    if check_declare_blockers(state, player_id).is_ok() {
        actions.push(LegalAction::DeclareBlockers {
            options: block_options(state, player_id),
        });
    }

    if check_priority(state, player_id).is_err() {
        return actions;
    }
    // CR 508.1d: passing would declare no attackers.
    if !must_declare_attackers(state, player_id) {
        actions.push(LegalAction::PassPriority);
    }

    actions.extend(mana_abilities(state, player_id));
    actions.extend(activated_abilities(state, player_id));
    actions.extend(land_plays(state, player_id));
    actions.extend(castable_spells(state, player_id));

    if check_declare_attackers(state, player_id).is_ok() {
        actions.push(LegalAction::DeclareAttackers {
            attack_targets: attack_targets(state, player_id),
            attackers: legal_attackers(state, player_id),
        });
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
            let produced = mana_produced(state, player_id, object_id, &ability.effect);
            if produced.is_empty() {
                continue;
            }
            let sacrifice_candidates =
                mana_ability_sacrifice_candidates(state, player_id, object_id, &ability.costs);
            actions.push(LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced: produced,
                costs: ability.costs.clone(),
                sacrifice_candidates,
            });
        }
    }
    actions
}

/// CR 602.2: every non-mana activated ability whose costs and targets can
/// be paid. A mana cost is paid as the ability is activated, from mana the
/// player may make then. The index counts every activated ability of the
/// object in its zone, including the ones that are not legal right now.
fn activated_abilities(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let mut actions = vec![];
    for &object_id in state.objects.keys() {
        if ability_controller(state, object_id).as_deref() != Some(player_id) {
            continue;
        }
        let Some((zone, _)) = state.find_zone(object_id) else {
            continue;
        };
        // CR 613: the abilities after continuous effects.
        let Some(card) = state.effective_card(object_id) else {
            continue;
        };
        for ability_index in 0..card.activated_abilities(zone).len() {
            // CR 601.2f: the ability with the cost it has now.
            let Ok((_, ability)) = ability_at(state, object_id, ability_index) else {
                continue;
            };
            let is_legal = !ability.is_mana_ability
                && check_activation(state, player_id, object_id, &ability).is_ok()
                && can_pay_besides_mana(state, player_id, object_id, &ability.costs);
            if !is_legal {
                continue;
            }
            let kinds = target_kinds(&ability);
            let fewest_targets = fewest_ability_targets(&ability, kinds.len());
            let requirements =
                TargetRequirement::each(state, (player_id, object_id), kinds, fewest_targets);
            if !has_enough_targets(&requirements, fewest_targets) {
                continue;
            }
            let mana_cost_symbols = mana_costs(&ability.costs)
                .iter()
                .flat_map(|cost| cost.symbol_strings())
                .collect();
            actions.push(LegalAction::ActivateAbility {
                object_id,
                ability_index,
                fewest_targets,
                target_requirements: requirements,
                mana_cost_symbols,
                description: ability_description(&ability),
                costs: ability.costs,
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

/// CR 305.1: the lands in the player's hand, and the lands in exile and in
/// the graveyard that an effect lets the player play.
fn land_plays(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    let graveyard = state
        .player_zones
        .get(player_id)
        .filter(|_| state.may_play_lands_from_graveyard(player_id))
        .map(|zones| zones.graveyard.clone())
        .unwrap_or_default();
    hand(state, player_id)
        .chain(state.exile.iter().copied())
        .chain(graveyard)
        .filter(|&object_id| check_land_play(state, player_id, object_id).is_ok())
        .map(|object_id| LegalAction::PlayLand { object_id })
        .collect()
}

/// CR 601.2c: how many of the first targets the player must choose, which
/// is every target unless the action lists a fewest.
fn required_targets(requirements: &[TargetRequirement], fewest: Option<usize>) -> usize {
    fewest.unwrap_or(requirements.len()).min(requirements.len())
}

/// CR 601.2c: an action can be taken when each target it must have has a
/// legal choice. Force of Vigor takes up to two targets, so it is cast with
/// none when there is no artifact or enchantment.
fn has_enough_targets(requirements: &[TargetRequirement], fewest: Option<usize>) -> bool {
    requirements[..required_targets(requirements, fewest)]
        .iter()
        .all(|requirement| !requirement.legal_targets.is_empty())
}

/// The spells the player can start to cast, from every zone a card can be
/// cast from (CR 601.3).
fn castable_spells(state: &GameState, player_id: &str) -> Vec<LegalAction> {
    cast_candidates(state, player_id)
        .filter_map(|object_id| {
            let ways = castable_ways(state, player_id, object_id).ok()?;
            let definition = &state.objects.get(&object_id)?.definition;
            let kinds = spell_target_requirements(definition);
            let fewest_targets = spell_fewest_targets(definition, kinds.len());
            let target_requirements =
                TargetRequirement::each(state, (player_id, object_id), kinds, fewest_targets);
            let has_targets = has_enough_targets(&target_requirements, fewest_targets);
            let listed = listed_cost(
                state,
                player_id,
                object_id,
                *ways.first()?,
                (
                    &target_requirements,
                    required_targets(&target_requirements, fewest_targets),
                ),
            )?;
            let bestow_target = ways
                .iter()
                .any(|way| is_bestow(&definition.casting, *way))
                .then(|| {
                    TargetRequirement::new(state, player_id, object_id, bestow_target_kinds())
                });
            has_targets.then_some(LegalAction::CastSpell {
                object_id,
                target_requirements,
                fewest_targets,
                mana_cost: listed.mana_cost,
                targeted_cost: listed.targeted,
                bestow_target,
                alternative_costs: alternative_costs(state, player_id, object_id, &ways),
            })
        })
        .collect()
}

/// One list of kinds for each target of the spell. Empty for a modal
/// spell, whose targets depend on the modes (CR 601.2c). The legal actions
/// come before X is announced (CR 601.2b). A spell with X is listed with
/// the targets of its largest X, such as March of Otherworldly Light ("mana
/// value X or less"). A spell with no X has X = 0 (CR 107.3).
fn spell_target_requirements(definition: &CardDefinition) -> Vec<Vec<TargetKind>> {
    let x = XCost::of_spell(definition).unannounced();
    match &definition.casting.modes {
        Some(_) => vec![],
        None => definition
            .spell_effect
            .as_ref()
            .map(target_requirements)
            .unwrap_or_default()
            .into_iter()
            .map(|mut kinds| {
                bind_x_in_kinds(&mut kinds, x);
                kinds
            })
            .collect(),
    }
}

/// CR 601.2c: the fewest of `slots` targets of a spell that is not modal.
/// A modal spell gets `None`, so every target of its chosen modes is
/// required.
fn spell_fewest_targets(definition: &CardDefinition, slots: usize) -> Option<usize> {
    match &definition.casting.modes {
        Some(_) => None,
        None => definition
            .spell_effect
            .as_ref()
            .and_then(|effect| fewest_effect_targets(effect, slots)),
    }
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
mod tests_ability_mana_costs;
#[cfg(test)]
mod tests_alternative_cost_changes;
#[cfg(test)]
mod tests_alternative_costs;
#[cfg(test)]
mod tests_attackers;
#[cfg(test)]
mod tests_casting;
#[cfg(test)]
mod tests_cost_changes;
#[cfg(test)]
mod tests_fewest_targets;
#[cfg(test)]
mod tests_flashback_graveyard;
#[cfg(test)]
mod tests_legal_targets;
#[cfg(test)]
mod tests_legality;
#[cfg(test)]
mod tests_mana_ability_costs_listed;
#[cfg(test)]
mod tests_opening_hand;
#[cfg(test)]
mod tests_pending_choice;
#[cfg(test)]
mod tests_protection;
#[cfg(test)]
mod tests_x_targets;
#[cfg(test)]
mod tests_x_targets_without_x;
#[cfg(test)]
mod tests_zero_targets;
