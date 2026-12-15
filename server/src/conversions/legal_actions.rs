use mtg_server_sdk::model as api;

use crate::engine::legal_actions::LegalAction;
use crate::game::effect::TargetKind;
use crate::game::mana::{ManaCost, ManaPool};
use crate::game::state::GameState;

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
    }
}

/// `state` is the game the action was computed for. The mana cost of a spell
/// is read from the card there, in CR 107.4 notation.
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
            ..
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
            mana_cost: state
                .objects
                .get(&object_id)
                .and_then(|card| card.definition.mana_cost.as_ref())
                .map(ManaCost::symbol_strings),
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
        LegalAction::DeclareAttackers => base(api::LegalActionType::DeclareAttackers),
        LegalAction::DeclareBlockers => base(api::LegalActionType::DeclareBlockers),
        LegalAction::MakeChoice => base(api::LegalActionType::MakeChoice),
        LegalAction::Concede => base(api::LegalActionType::Concede),
    }
}
