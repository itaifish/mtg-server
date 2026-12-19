use mtg_engine::engine::actions::cast::OptionalCostOffer;
use mtg_engine::engine::actions::mana_side_effect_label;
use mtg_engine::engine::legal_actions::{
    AlternativeWayCost, BlockOption, LegalAction, RelatedTargets, TargetRequirement, TargetedCost,
};
use mtg_engine::game::ability::AbilityCost;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::effect::extended::ExtendedTargetKind;
use mtg_engine::game::effect::TargetKind;
use mtg_engine::game::mana::{ManaCost, ManaPool, ManaSymbol};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{AttackTarget, GameState};
use mtg_engine::game::zone::ZoneType;
use mtg_server_sdk::model as api;

use super::actions::ALTERNATIVE_WAYS;
use crate::conversions::{Convert, ConvertInto};

const NO_MANA: ManaSymbol = ManaSymbol::Generic(0);
const TARGET_SEPARATOR: &str = ", ";
const UNKNOWN_CARD: &str = "this card";

impl Convert<TargetKind> for api::TargetKind {
    fn convert(kind: TargetKind) -> Self {
        match kind {
            TargetKind::Player => Self::Player,
            TargetKind::Creature => Self::Creature,
            TargetKind::Planeswalker => Self::Planeswalker,
            TargetKind::Battle => Self::Battle,
            TargetKind::Artifact => Self::Artifact,
            TargetKind::Enchantment => Self::Enchantment,
            TargetKind::Land => Self::Land,
            TargetKind::Permanent => Self::Permanent,
            TargetKind::Spell => Self::Spell,
            TargetKind::Extended(ExtendedTargetKind::Opponent) => Self::Player,
            // The API has no kind for a card in a graveyard. The engine
            // offers such targets through a decision, with the legal cards.
            TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => Self::Permanent,
            TargetKind::Extended(
                ExtendedTargetKind::Restricted { kind, .. }
                | ExtendedTargetKind::ControlledBy { kind, .. },
            ) => (*kind).convert_into(),
        }
    }
}

impl Convert<TargetRequirement> for api::TargetRequirement {
    fn convert(requirement: TargetRequirement) -> Self {
        Self {
            valid_kinds: requirement
                .kinds
                .into_iter()
                .map(ConvertInto::convert_into)
                .collect(),
            legal_targets: requirement
                .legal_targets
                .iter()
                .map(ConvertInto::convert_into)
                .collect(),
            relation: requirement.relation.as_ref().map(target_relation_info),
        }
    }
}

fn target_relation_info(relation: &RelatedTargets) -> api::TargetRelation {
    api::TargetRelation {
        of_target: relation.of_target as i32,
        choices: relation
            .choices
            .iter()
            .map(|(earlier, related)| api::RelatedTargets {
                earlier_target: earlier.convert_into(),
                legal_targets: related.iter().map(ConvertInto::convert_into).collect(),
            })
            .collect(),
    }
}

fn base(action_type: api::LegalActionType) -> api::LegalAction {
    api::LegalAction {
        action_type,
        object_id: None,
        ability_index: None,
        target_requirements: None,
        fewest_targets: None,
        bestow_target: None,
        mana_cost: None,
        alternative_costs: None,
        optional_costs: None,
        mana_produced: None,
        description: None,
        costs: None,
        target_costs: None,
        attack_targets: None,
        attackers: None,
        block_options: None,
        sacrifice_candidates: None,
    }
}

fn ability_cost_info(cost: &AbilityCost) -> Option<api::AbilityCostInfo> {
    let (kind, amount) = match cost {
        AbilityCost::Mana(_)
        | AbilityCost::ReturnUnblockedAttacker
        | AbilityCost::ReturnLandToHand => return None,
        AbilityCost::DiscardSelf => (api::AbilityCostKind::Discard, None),
        AbilityCost::TapSelf => (api::AbilityCostKind::Tap, None),
        AbilityCost::SacrificeSelf => (api::AbilityCostKind::SacrificeSelf, None),
        AbilityCost::Sacrifice { count, .. } => {
            (api::AbilityCostKind::Sacrifice, Some(*count as i32))
        }
        AbilityCost::PayLife(amount) => (api::AbilityCostKind::PayLife, Some(*amount as i32)),
        AbilityCost::ExileSelf => (api::AbilityCostKind::ExileSelf, None),
        AbilityCost::ExileFromGraveyard { count, .. } | AbilityCost::ExileFromHand(count) => {
            (api::AbilityCostKind::ExileSelf, Some(*count as i32))
        }
        AbilityCost::Discard(count) => (api::AbilityCostKind::Discard, Some(*count as i32)),
        AbilityCost::PayEnergy(amount) => (api::AbilityCostKind::PayEnergy, Some(*amount as i32)),
        AbilityCost::RemoveCounters { count, .. } => {
            (api::AbilityCostKind::RemoveCounters, Some(*count as i32))
        }
        AbilityCost::Loyalty(change) => (api::AbilityCostKind::Loyalty, Some(*change)),
        AbilityCost::ExertSelf => (api::AbilityCostKind::Exert, None),
        AbilityCost::TapAnotherCreature => (api::AbilityCostKind::Tap, None),
        AbilityCost::RemoveCountersAmong { count, .. } => {
            (api::AbilityCostKind::RemoveCounters, Some(*count as i32))
        }
    };
    Some(api::AbilityCostInfo {
        kind,
        amount,
        description: cost.text(),
    })
}

fn attack_target_info(target: &AttackTarget, state: &GameState) -> api::AttackTargetInfo {
    match target {
        AttackTarget::Player(player_id) => api::AttackTargetInfo {
            player_id: player_id.clone(),
            planeswalker_id: None,
        },
        AttackTarget::Planeswalker(object_id) => api::AttackTargetInfo {
            player_id: state
                .objects
                .get(object_id)
                .map(|card| card.controller().clone())
                .unwrap_or_default(),
            planeswalker_id: Some(*object_id as i64),
        },
        AttackTarget::Battle(object_id) => api::AttackTargetInfo {
            player_id: state
                .objects
                .get(object_id)
                .and_then(|card| card.protector.clone())
                .unwrap_or_default(),
            planeswalker_id: None,
        },
    }
}

/// The cost as a player reads it, one CR 107.4 string per symbol. CR 118.7:
/// a `{0}` that a cost reduction left in place of generic mana is dropped
/// next to other symbols, and a mana cost reduced to nothing is `{0}`.
fn listed_symbols(cost: &ManaCost) -> Vec<String> {
    let symbols: Vec<String> = cost
        .symbols
        .iter()
        .filter(|symbol| **symbol != NO_MANA)
        .map(ToString::to_string)
        .collect();
    if symbols.is_empty() && !cost.symbols.is_empty() {
        vec![NO_MANA.to_string()]
    } else {
        symbols
    }
}

fn cost_text(cost: &ManaCost) -> String {
    let symbols = listed_symbols(cost);
    if symbols.is_empty() {
        NO_MANA.to_string()
    } else {
        symbols.concat()
    }
}

fn target_name(state: &GameState, target: &SpellTarget) -> String {
    match target {
        SpellTarget::Player(player_id) => player_id.clone(),
        SpellTarget::Object(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.definition.name.clone())
            .unwrap_or_default(),
    }
}

/// CR 601.2f: the condition for a cost that only some legal targets give.
fn targeted_cost_text(state: &GameState, cost: &TargetedCost) -> String {
    let names: Vec<String> = cost
        .targets
        .iter()
        .map(|target| target_name(state, target))
        .collect();
    format!(
        "Costs {} with one of these targets: {}.",
        cost_text(&cost.mana_cost),
        names.join(TARGET_SEPARATOR)
    )
}

/// `None` for a kind that the API has no way for.
fn alternative_cost_info(cost: &AlternativeWayCost) -> Option<api::AlternativeCost> {
    let (cast_way, _) = ALTERNATIVE_WAYS
        .iter()
        .find(|(_, kind)| *kind == cost.kind)?;
    Some(api::AlternativeCost {
        cast_way: cast_way.clone(),
        mana_cost: listed_symbols(&cost.mana_cost),
        description: cost.description.clone(),
    })
}

/// `None` when no cost has a way in the API.
fn alternative_costs_info(costs: &[AlternativeWayCost]) -> Option<Vec<api::AlternativeCost>> {
    let infos: Vec<api::AlternativeCost> = costs.iter().filter_map(alternative_cost_info).collect();
    (!infos.is_empty()).then_some(infos)
}

fn optional_cost_info(offer: OptionalCostOffer) -> api::OptionalCost {
    api::OptionalCost {
        index: offer.index as i32,
        label: offer.label,
        mana_cost: listed_symbols(&offer.mana),
        total_mana_cost: listed_symbols(&offer.total),
    }
}

/// CR 601.2b: `None` when the card has no optional additional cost.
fn optional_costs_info(
    state: &GameState,
    caster: &str,
    object_id: ObjectId,
) -> Option<Vec<api::OptionalCost>> {
    let infos: Vec<api::OptionalCost> = state
        .optional_cost_offers(caster, object_id)
        .into_iter()
        .map(optional_cost_info)
        .collect();
    (!infos.is_empty()).then_some(infos)
}

fn target_cost_info(cost: &TargetedCost) -> api::TargetCost {
    api::TargetCost {
        targets: cost.targets.iter().map(ConvertInto::convert_into).collect(),
        mana_cost: listed_symbols(&cost.mana_cost),
    }
}

fn block_option_info(option: &BlockOption) -> api::BlockOption {
    api::BlockOption {
        attacker_id: option.attacker as i64,
        blocker_ids: option.blockers.iter().map(|id| *id as i64).collect(),
        minimum_blockers: option.minimum_blockers as i32,
    }
}

/// CR 117.1: a player casts a spell while holding priority.
#[cfg(test)]
pub fn legal_action_info(action: LegalAction, state: &GameState) -> api::LegalAction {
    legal_action_info_for(action, state, &state.priority_player().id)
}

/// `state` is the game the action was computed for, and `player_id` the
/// player it was computed for. The cost of a spell is the total cost the
/// engine worked out for that player (CR 601.2f), in CR 107.4 notation.
/// When only some of the legal targets lower it, `target_costs` has the
/// lower cost with those targets, and the description says the same in
/// words.
pub fn legal_action_info_for(
    action: LegalAction,
    state: &GameState,
    player_id: &str,
) -> api::LegalAction {
    match action {
        LegalAction::PassPriority => base(api::LegalActionType::PassPriority),
        LegalAction::PlayLand { object_id } => api::LegalAction {
            object_id: Some(object_id as i64),
            ..base(api::LegalActionType::PlayLand)
        },
        LegalAction::CastSpell {
            object_id,
            target_requirements,
            fewest_targets,
            mana_cost,
            targeted_cost,
            bestow_target,
            alternative_costs,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            target_requirements: Some(
                target_requirements
                    .into_iter()
                    .map(ConvertInto::convert_into)
                    .collect(),
            ),
            fewest_targets: fewest_targets.map(|fewest| fewest as i32),
            bestow_target: bestow_target.map(ConvertInto::convert_into),
            mana_cost: Some(listed_symbols(&mana_cost)),
            alternative_costs: alternative_costs_info(&alternative_costs),
            optional_costs: optional_costs_info(state, player_id, object_id),
            target_costs: targeted_cost
                .as_ref()
                .map(|cost| vec![target_cost_info(cost)]),
            description: targeted_cost
                .as_ref()
                .map(|cost| targeted_cost_text(state, cost)),
            ..base(api::LegalActionType::CastSpell)
        },
        LegalAction::ActivateManaAbility {
            object_id,
            ability_index,
            mana_produced,
            costs,
            sacrifice_candidates,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            ability_index: Some(ability_index as i32),
            mana_produced: Some((&ManaPool::from(mana_produced.as_slice())).convert_into()),
            costs: Some(costs.iter().filter_map(ability_cost_info).collect()),
            sacrifice_candidates: (!sacrifice_candidates.is_empty()).then(|| {
                sacrifice_candidates
                    .iter()
                    .map(|object_id| *object_id as i64)
                    .collect()
            }),
            description: mana_side_effect(state, object_id, ability_index),
            ..base(api::LegalActionType::ActivateManaAbility)
        },
        LegalAction::ActivateAbility {
            object_id,
            ability_index,
            target_requirements,
            fewest_targets,
            mana_cost_symbols,
            costs,
            description,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            ability_index: Some(ability_index as i32),
            target_requirements: Some(
                target_requirements
                    .into_iter()
                    .map(ConvertInto::convert_into)
                    .collect(),
            ),
            fewest_targets: fewest_targets.map(|fewest| fewest as i32),
            mana_cost: (!mana_cost_symbols.is_empty()).then_some(mana_cost_symbols),
            costs: Some(costs.iter().filter_map(ability_cost_info).collect()),
            description: Some(description),
            ..base(api::LegalActionType::ActivateAbility)
        },
        LegalAction::DeclareAttackers {
            attack_targets,
            attackers,
        } => api::LegalAction {
            attack_targets: Some(
                attack_targets
                    .iter()
                    .map(|target| attack_target_info(target, state))
                    .collect(),
            ),
            attackers: Some(attackers.into_iter().map(|id| id as i64).collect()),
            ..base(api::LegalActionType::DeclareAttackers)
        },
        LegalAction::DeclareBlockers { options } => api::LegalAction {
            block_options: Some(options.iter().map(block_option_info).collect()),
            ..base(api::LegalActionType::DeclareBlockers)
        },
        LegalAction::MakeChoice => base(api::LegalActionType::MakeChoice),
        LegalAction::Concede => base(api::LegalActionType::Concede),
        LegalAction::RevealOpeningHand { object_id } => api::LegalAction {
            object_id: Some(object_id as i64),
            description: Some(opening_hand_text(state, object_id)),
            ..base(api::LegalActionType::RevealOpeningHand)
        },
    }
}

/// CR 605.1a: what the mana ability does besides adding mana, such as
/// Barbarian Ring's damage to its controller.
fn mana_side_effect(
    state: &GameState,
    object_id: ObjectId,
    ability_index: usize,
) -> Option<String> {
    state
        .effective_card(object_id)?
        .activated_abilities(ZoneType::Battlefield)
        .get(ability_index)
        .and_then(|ability| mana_side_effect_label(&ability.effect))
}

/// CR 103.6a, 103.6b: what the opening hand action does with the card.
fn opening_hand_text(state: &GameState, object_id: ObjectId) -> String {
    let card = state.objects.get(&object_id).map(|card| &card.definition);
    let name = card.map_or(UNKNOWN_CARD, |card| card.name.as_str());
    if card.is_some_and(|card| card.casting.opening_hand_battlefield) {
        format!("Begin the game with {name} on the battlefield")
    } else {
        format!("Reveal {name} from your opening hand")
    }
}

#[cfg(test)]
mod tests_alternative_costs;
#[cfg(test)]
mod tests_battle_kind;
#[cfg(test)]
mod tests_bestow_target;
#[cfg(test)]
mod tests_carried_cost;
#[cfg(test)]
mod tests_fewest_targets;
#[cfg(test)]
mod tests_listed_cost_labels;
#[cfg(test)]
mod tests_opening_hand;
#[cfg(test)]
mod tests_optional_costs;
#[cfg(test)]
mod tests_optional_costs_caster;
#[cfg(test)]
mod tests_target_costs;
#[cfg(test)]
mod tests_target_relation;
#[cfg(test)]
mod tests_targeted_cost;
