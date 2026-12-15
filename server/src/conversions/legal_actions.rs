use mtg_server_sdk::model as api;

use crate::engine::legal_actions::LegalAction;
use crate::game::ability::AbilityCost;
use crate::game::effect::extended::ExtendedTargetKind;
use crate::game::effect::TargetKind;
use crate::game::mana::ManaPool;
use crate::game::state::{AttackTarget, GameState};

impl From<TargetKind> for api::TargetKind {
    fn from(kind: TargetKind) -> Self {
        match kind {
            TargetKind::Player => Self::Player,
            TargetKind::Creature => Self::Creature,
            TargetKind::Planeswalker => Self::Planeswalker,
            TargetKind::Artifact => Self::Artifact,
            TargetKind::Enchantment => Self::Enchantment,
            TargetKind::Land => Self::Land,
            TargetKind::Permanent => Self::Permanent,
            TargetKind::Spell => Self::Spell,
            TargetKind::Extended(ExtendedTargetKind::Opponent) => Self::Player,
            // The API has no kind for a card in a graveyard. The engine
            // offers such targets through a decision, with the legal cards.
            TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => Self::Permanent,
            TargetKind::Extended(ExtendedTargetKind::Restricted { kind, .. }) => (*kind).into(),
        }
    }
}

fn base(action_type: api::LegalActionType) -> api::LegalAction {
    api::LegalAction {
        action_type,
        object_id: None,
        ability_index: None,
        target_requirements: None,
        mana_cost: None,
        mana_produced: None,
        description: None,
        costs: None,
        attack_targets: None,
    }
}

fn ability_cost_info(cost: &AbilityCost) -> Option<api::AbilityCostInfo> {
    let (kind, amount) = match cost {
        AbilityCost::Mana(_) | AbilityCost::ReturnUnblockedAttacker => return None,
        AbilityCost::DiscardSelf => (api::AbilityCostKind::Discard, None),
        AbilityCost::TapSelf => (api::AbilityCostKind::Tap, None),
        AbilityCost::SacrificeSelf => (api::AbilityCostKind::SacrificeSelf, None),
        AbilityCost::Sacrifice { count, .. } => {
            (api::AbilityCostKind::Sacrifice, Some(*count as i32))
        }
        AbilityCost::PayLife(amount) => (api::AbilityCostKind::PayLife, Some(*amount as i32)),
        AbilityCost::ExileSelf => (api::AbilityCostKind::ExileSelf, None),
        AbilityCost::ExileFromGraveyard { count, .. } => {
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

/// `state` is the game the action was computed for. The cost of a spell is
/// the total cost the engine worked out (CR 601.2f), in CR 107.4 notation.
pub fn legal_action_info(action: LegalAction, state: &GameState) -> api::LegalAction {
    match action {
        LegalAction::PassPriority => base(api::LegalActionType::PassPriority),
        LegalAction::PlayLand { object_id } => api::LegalAction {
            object_id: Some(object_id as i64),
            ..base(api::LegalActionType::PlayLand)
        },
        LegalAction::CastSpell {
            object_id,
            target_requirements,
            mana_cost,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            target_requirements: Some(
                target_requirements
                    .into_iter()
                    .map(|kinds| api::TargetRequirement {
                        valid_kinds: kinds.into_iter().map(Into::into).collect(),
                    })
                    .collect(),
            ),
            mana_cost: Some(mana_cost.symbol_strings()),
            ..base(api::LegalActionType::CastSpell)
        },
        LegalAction::ActivateManaAbility {
            object_id,
            ability_index,
            mana_produced,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            ability_index: Some(ability_index as i32),
            mana_produced: Some((&ManaPool::from(mana_produced.as_slice())).into()),
            ..base(api::LegalActionType::ActivateManaAbility)
        },
        LegalAction::ActivateAbility {
            object_id,
            ability_index,
            target_requirements,
            mana_cost_symbols,
            costs,
            description,
        } => api::LegalAction {
            object_id: Some(object_id as i64),
            ability_index: Some(ability_index as i32),
            target_requirements: Some(
                target_requirements
                    .into_iter()
                    .map(|kinds| api::TargetRequirement {
                        valid_kinds: kinds.into_iter().map(Into::into).collect(),
                    })
                    .collect(),
            ),
            mana_cost: (!mana_cost_symbols.is_empty()).then_some(mana_cost_symbols),
            costs: Some(costs.iter().filter_map(ability_cost_info).collect()),
            description: Some(description),
            ..base(api::LegalActionType::ActivateAbility)
        },
        LegalAction::DeclareAttackers { attack_targets } => api::LegalAction {
            attack_targets: Some(
                attack_targets
                    .iter()
                    .map(|target| attack_target_info(target, state))
                    .collect(),
            ),
            ..base(api::LegalActionType::DeclareAttackers)
        },
        LegalAction::DeclareBlockers => base(api::LegalActionType::DeclareBlockers),
        LegalAction::MakeChoice => base(api::LegalActionType::MakeChoice),
        LegalAction::Concede => base(api::LegalActionType::Concede),
    }
}
