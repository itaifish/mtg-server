//! What an engine action commits to, for matching the purposeful bot's
//! actions against the actions a path through the environment's decision
//! tree applies.
//!
//! The rules:
//! 1. Mana abilities never count. The bot taps sources before it casts,
//!    and the environment pays inside the cast, so the two logs differ
//!    there even when the game ends up the same.
//! 2. A cast matches on its object. Its way, modes, X and targets match
//!    only when both casts name them: the bot may leave a choice for a
//!    later decision that the environment's tree makes inside the cast.
//! 3. An activation matches on its object, ability and targets. The
//!    payment does not count.
//! 4. Attackers and blockers match as sets, and so do the objects of a
//!    `choose_objects` answer.
//! 5. Every other action matches when it is the same action.

use std::collections::BTreeSet;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::{CastRequest, CastWay};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::DecisionAnswer;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CastChoices {
    pub way: Option<CastWay>,
    pub modes: Option<Vec<u32>>,
    pub x: Option<u32>,
    pub targets: Option<Vec<SpellTarget>>,
}

fn agree<T: PartialEq>(left: &Option<T>, right: &Option<T>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    }
}

impl CastChoices {
    fn of(request: &CastRequest) -> Self {
        Self {
            way: request.way,
            modes: request.modes.clone(),
            x: request.x,
            targets: request.targets.clone(),
        }
    }

    fn agrees(&self, other: &Self) -> bool {
        agree(&self.way, &other.way)
            && agree(&self.modes, &other.modes)
            && agree(&self.x, &other.x)
            && agree(&self.targets, &other.targets)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signature {
    Pass,
    PlayLand(ObjectId),
    Cast {
        object: ObjectId,
        choices: CastChoices,
    },
    Activate {
        object: ObjectId,
        ability: usize,
        targets: Vec<SpellTarget>,
    },
    /// The attackers or blockers, each as its JSON text, sorted.
    Combat(BTreeSet<String>),
    Answer(DecisionAnswer),
    /// Any other action, as its JSON text.
    Other(String),
}

fn sorted(answer: &DecisionAnswer) -> DecisionAnswer {
    match answer {
        DecisionAnswer::Objects(objects) => {
            let mut objects = objects.clone();
            objects.sort_by_key(|target| serde_json::to_string(target).unwrap_or_default());
            DecisionAnswer::Objects(objects)
        }
        other => other.clone(),
    }
}

fn json_set<T: serde::Serialize>(items: &[T]) -> BTreeSet<String> {
    items
        .iter()
        .map(|item| serde_json::to_string(item).unwrap_or_default())
        .collect()
}

impl Signature {
    /// `None` for a mana ability, which never counts.
    pub fn of(action: &GameAction) -> Option<Self> {
        let signature = match action {
            GameAction::ActivateManaAbility { .. } => return None,
            GameAction::PassPriority => Self::Pass,
            GameAction::PlayLand { object_id } => Self::PlayLand(*object_id),
            GameAction::CastSpell { request, .. } => Self::Cast {
                object: request.object_id,
                choices: CastChoices::of(request),
            },
            GameAction::ActivateAbility {
                object_id,
                ability_index,
                targets,
                ..
            } => Self::Activate {
                object: *object_id,
                ability: *ability_index,
                targets: targets.clone(),
            },
            GameAction::DeclareAttackers { attackers } => Self::Combat(json_set(attackers)),
            GameAction::DeclareBlockers { blockers } => Self::Combat(json_set(blockers)),
            GameAction::MakeChoice { answer } => Self::Answer(sorted(answer)),
            other => Self::Other(serde_json::to_string(other).unwrap_or_default()),
        };
        Some(signature)
    }

    pub fn matches(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Cast {
                    object: left,
                    choices: left_choices,
                },
                Self::Cast {
                    object: right,
                    choices: right_choices,
                },
            ) => left == right && left_choices.agrees(right_choices),
            _ => self == other,
        }
    }
}

/// The signatures of the actions that count, in order.
pub fn signatures(entries: &[LoggedAction]) -> Vec<Signature> {
    entries
        .iter()
        .filter_map(|entry| Signature::of(&entry.action.action))
        .collect()
}

fn collect_numbers(value: &Value, into: &mut BTreeSet<u64>) {
    match value {
        Value::Number(number) => into.extend(number.as_u64()),
        Value::Array(items) => items.iter().for_each(|item| collect_numbers(item, into)),
        Value::Object(fields) => fields.values().for_each(|item| collect_numbers(item, into)),
        _ => {}
    }
}

/// Every number in the actions, mana abilities included. Object ids are
/// among them, and a path search tries first the candidates that point at
/// them. A number that is not an object id only reorders the search.
pub fn mentioned_numbers(entries: &[LoggedAction]) -> BTreeSet<u64> {
    let mut numbers = BTreeSet::new();
    for entry in entries {
        if let Ok(value) = serde_json::to_value(&entry.action.action) {
            collect_numbers(&value, &mut numbers);
        }
    }
    numbers
}
