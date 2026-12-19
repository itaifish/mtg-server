use serde::{Deserialize, Serialize};

use super::card::{ObjectId, PlayerId};
use super::effect::Effect;
use super::event::PendingTrigger;
use super::state::ZoneStay;

/// CR 405.1: a spell or an ability on the stack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackEntry {
    pub kind: StackEntryKind,
    pub controller: PlayerId,
    /// CR 601.2c, 603.3d: chosen as the entry goes on the stack.
    pub targets: Vec<SpellTarget>,
    /// CR 400.7, 608.2b: the zone timestamp of each object target when
    /// `targets` was set. A target that changed zones since is illegal. A
    /// game saved before this field existed checks no timestamps.
    #[serde(default)]
    pub target_epochs: Vec<Option<u64>>,
    /// CR 601.2b
    pub mode_choices: Vec<u32>,
    /// CR 107.3: the value of X. Zero for a cost with no {X}. A game saved
    /// before this field existed has no X on the stack.
    #[serde(default)]
    pub x: u32,
    /// CR 109.1: the object id of the entry. A spell has the id of its card,
    /// and an ability gets a new id as it goes on the stack, so
    /// it can be targeted and countered.
    #[serde(default)]
    pub id: ObjectId,
    /// CR 400.7, 113.7a: the object the source was as the entry went on
    /// the stack. `push_to_stack` fills an empty one. A game saved before
    /// this field existed has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_stay: Option<ZoneStay>,
}

impl StackEntry {
    pub fn spell(
        object_id: ObjectId,
        controller: impl Into<PlayerId>,
        targets: Vec<SpellTarget>,
        x: u32,
    ) -> Self {
        Self {
            kind: StackEntryKind::Spell { object_id },
            controller: controller.into(),
            targets,
            target_epochs: vec![],
            mode_choices: vec![],
            x,
            id: object_id,
            source_stay: None,
        }
    }

    /// CR 603.3: the ability that `trigger` puts on the stack.
    pub fn triggered_ability(trigger: PendingTrigger, targets: Vec<SpellTarget>) -> Self {
        Self {
            kind: StackEntryKind::Ability {
                source_id: trigger.source_id,
                effect: Box::new(trigger.effect),
                description: trigger.description,
                triggered: true,
            },
            controller: trigger.controller,
            targets,
            target_epochs: vec![],
            mode_choices: vec![],
            x: 0,
            id: 0,
            source_stay: None,
        }
    }

    /// The card of a spell, or the object that an ability came from.
    pub fn source_id(&self) -> ObjectId {
        match &self.kind {
            StackEntryKind::Spell { object_id } => *object_id,
            StackEntryKind::Ability { source_id, .. } => *source_id,
        }
    }

    fn is_spell(&self, id: ObjectId) -> bool {
        matches!(&self.kind, StackEntryKind::Spell { object_id } if *object_id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StackEntryKind {
    /// CR 112.1: the card is on the stack.
    Spell { object_id: ObjectId },
    /// CR 113.7a: the ability is on the stack and its source stays where it is.
    Ability {
        source_id: ObjectId,
        effect: Box<Effect>,
        description: String,
        /// CR 603: a triggered ability, rather than an activated one.
        #[serde(default)]
        triggered: bool,
    },
}

/// CR 115.1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpellTarget {
    Player(PlayerId),
    Object(ObjectId),
}

/// CR 405: the top of the stack is the last element.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Stack {
    entries: Vec<StackEntry>,
}

impl Stack {
    pub fn push(&mut self, entry: StackEntry) {
        self.entries.push(entry);
    }

    pub fn pop(&mut self) -> Option<StackEntry> {
        self.entries.pop()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn entries(&self) -> &[StackEntry] {
        &self.entries
    }

    /// Whether the card `object_id` is on the stack as a spell.
    /// CR 113.7a: an ability on the stack is independent of its source, so
    /// the source of an ability does not count.
    pub fn contains(&self, object_id: &ObjectId) -> bool {
        self.entries.iter().any(|entry| entry.is_spell(*object_id))
    }

    /// Takes the spell `object_id` off the stack. Abilities stay (CR 113.7a).
    pub fn remove(&mut self, object_id: &ObjectId) {
        self.entries.retain(|entry| !entry.is_spell(*object_id));
    }

    /// The entry with this id, spell or ability.
    pub fn entry(&self, id: ObjectId) -> Option<&StackEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn entry_mut(&mut self, id: ObjectId) -> Option<&mut StackEntry> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    /// CR 113.7a: the object that the topmost ability of `source_id` has as
    /// its source.
    pub(crate) fn ability_source_stay(&self, source_id: ObjectId) -> Option<ZoneStay> {
        self.entries
            .iter()
            .rev()
            .filter(|entry| matches!(entry.kind, StackEntryKind::Ability { .. }))
            .filter(|entry| entry.source_id() == source_id)
            .find_map(|entry| entry.source_stay)
    }

    /// CR 701.6a: removes the ability with this id. A spell stays, since
    /// countering a spell moves its card.
    pub fn remove_ability(&mut self, id: ObjectId) -> bool {
        let before = self.entries.len();
        self.entries.retain(|entry| {
            !(entry.id == id && matches!(entry.kind, StackEntryKind::Ability { .. }))
        });
        self.entries.len() != before
    }

    /// CR 800.4a: when a player leaves the game, the abilities that the
    /// player controls on the stack cease to exist. `players` are the
    /// players still in the game.
    pub fn remove_abilities_of_other_players(&mut self, players: &[PlayerId]) {
        self.entries.retain(|entry| {
            matches!(entry.kind, StackEntryKind::Spell { .. })
                || players.contains(&entry.controller)
        });
    }

    #[cfg(any(test, feature = "soak"))]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests;
