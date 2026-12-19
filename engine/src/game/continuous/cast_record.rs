use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};
use crate::game::casting::{AlternativeCostKind, CastWay};
use crate::game::effect::Effect;
use crate::game::keyword::Keyword;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::state::{GameState, ZoneStay};
use crate::game::zone::ZoneType;

/// CR 601.2: the choices made as a spell was cast. The spell reads them as
/// it resolves, and the permanent it becomes reads them while it stays on
/// the battlefield.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CastRecord {
    pub caster: PlayerId,
    pub way: CastWay,
    /// CR 118.9: the alternative cost that was paid, if any.
    pub alternative: Option<AlternativeCostKind>,
    /// CR 702.33: indexes of the optional additional costs that were paid.
    pub optional_costs: Vec<u32>,
    /// CR 700.2a: the chosen modes, in printed order.
    #[serde(default)]
    pub modes: Vec<u32>,
    /// CR 107.3a
    pub x: u32,
    /// CR 702.146a (converge)
    pub colors_spent: Vec<Color>,
    /// CR 601.2h: one entry for each mana of a color spent on the spell.
    #[serde(default)]
    pub colored_mana_spent: Vec<Color>,
    /// CR 601.2b, 601.2c: the effect of the spell with its modes and X.
    pub effect: Option<Effect>,
    /// CR 106.6: mana spent on the spell gave it haste until end of turn.
    #[serde(default)]
    pub gains_haste: bool,
    /// CR 106.6: mana spent on the spell says the spell can't be countered.
    #[serde(default, skip_serializing_if = "is_false")]
    pub cant_be_countered: bool,
    /// When the spell became a permanent. `None` while it is a spell.
    pub permanent_epoch: Option<u64>,
    /// CR 400.7, 601.2a: the timestamp the card got as the spell was cast.
    /// It tells one cast of the card from another. A record saved before
    /// this field existed has 0.
    #[serde(default)]
    pub started_at: u64,
    /// CR 601.2h: how much mana was spent to cast the spell.
    #[serde(default)]
    pub mana_spent: u32,
    /// CR 702.56a: how many times the replicate cost was paid.
    #[serde(default)]
    pub replicate_count: u32,
    /// CR 702.153a: the power of the creature sacrificed for casualty.
    #[serde(default)]
    pub casualty_power: Option<u32>,
    /// CR 702.88a: the spell was cast from its owner's hand.
    #[serde(default)]
    pub from_hand: bool,
    /// CR 601.2h: the cards exiled to pay the spell's costs.
    #[serde(default)]
    pub exiled_cost_cards: Vec<ObjectId>,
    /// CR 702.34a: the spell was cast from a graveyard with flashback that
    /// an effect gave it, for its mana cost.
    #[serde(default)]
    pub granted_flashback: bool,
    /// CR 702.47a: the cards revealed from the hand and spliced onto the
    /// spell.
    #[serde(default)]
    pub spliced: Vec<ObjectId>,
    /// CR 118.8, 608.2h: the mana value of the permanent sacrificed to pay
    /// an additional cost, as it last existed on the battlefield.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sacrificed_mana_value: Option<u32>,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl CastRecord {
    /// How much mana of `color` was spent to cast the spell.
    pub fn mana_of_color_spent(&self, color: Color) -> u32 {
        let spent = self
            .colored_mana_spent
            .iter()
            .filter(|spent| **spent == color)
            .count();
        u32::try_from(spent).unwrap_or(u32::MAX)
    }

    pub(super) fn is_spell(&self) -> bool {
        self.permanent_epoch.is_none()
    }

    /// CR 702.33d
    pub fn was_kicked(&self) -> bool {
        !self.optional_costs.is_empty()
    }
}

impl GameState {
    /// CR 400.7c: whether the permanent at `permanent_epoch` is the one
    /// the spell cast at `started_at` became. A record saved before the
    /// cast start was recorded has 0, and its permanent epoch is enough.
    pub(crate) fn cast_became_permanent_at(
        &self,
        object_id: ObjectId,
        started_at: u64,
        permanent_epoch: u64,
    ) -> bool {
        let Some(record) = self.continuous_effects.cast_records.get(&object_id) else {
            return false;
        };
        let same_cast = record.started_at == 0 || record.started_at == started_at;
        same_cast && record.permanent_epoch == Some(permanent_epoch)
    }

    /// CR 702.34a: the spell on the stack was cast for its flashback cost.
    pub(crate) fn was_cast_with_flashback(&self, object_id: ObjectId) -> bool {
        self.cast_record(object_id).is_some_and(|record| {
            record.granted_flashback
                || (record.way != CastWay::Normal
                    && record.alternative == Some(AlternativeCostKind::Flashback))
        })
    }

    /// CR 702.103b: the spell on the stack was cast bestowed, so it is an
    /// Aura enchantment spell with enchant creature.
    pub(super) fn is_bestowed_spell(&self, object_id: ObjectId) -> bool {
        self.cast_record(object_id).is_some_and(|record| {
            record.is_spell()
                && record.way != CastWay::Normal
                && record.alternative == Some(AlternativeCostKind::Bestow)
        })
    }

    /// `amount` when the spell or permanent was cast for an alternative
    /// cost of `kind`, and 0 otherwise.
    pub(crate) fn amount_if_cast_for(
        &self,
        object_id: ObjectId,
        kind: AlternativeCostKind,
        amount: u32,
    ) -> u32 {
        let paid = self
            .cast_record(object_id)
            .is_some_and(|record| record.alternative == Some(kind));
        if paid {
            amount
        } else {
            0
        }
    }

    /// CR 702.88a: the resolving spell has rebound and was cast from its
    /// owner's hand. CR 707.10: a copy of a spell was not cast from a hand.
    pub(crate) fn rebounds(&self, object_id: ObjectId) -> bool {
        let has_rebound = self.objects.get(&object_id).is_some_and(|card| {
            !card.is_copy && card.definition.keywords.contains_key(&Keyword::Rebound)
        });
        has_rebound
            && self
                .cast_record(object_id)
                .is_some_and(|record| record.from_hand)
    }

    /// How the spell `object_id` was cast, or how the permanent it became
    /// was. `None` for an object that changed zones since (CR 400.7).
    pub fn cast_record(&self, object_id: ObjectId) -> Option<&CastRecord> {
        let record = self.continuous_effects.cast_records.get(&object_id)?;
        let zone = self.find_zone(object_id).map(|(zone, _)| zone);
        let still_same_object = match (record.permanent_epoch, zone) {
            // A resolving spell stays on the stack until it finishes. A
            // token being created is in no zone.
            (None, None | Some(ZoneType::Stack)) => true,
            (Some(epoch), Some(ZoneType::Battlefield)) => self
                .objects
                .get(&object_id)
                .is_some_and(|card| card.zone_timestamp == epoch),
            _ => false,
        };
        still_same_object.then_some(record)
    }

    /// The record of `object_id` as its entry event is read. CR 608.3: a
    /// permanent spell that just entered from the stack still holds the
    /// record of the spell until its entry finishes.
    pub(crate) fn entering_cast_record(
        &self,
        object_id: ObjectId,
        entered_from_stack: bool,
    ) -> Option<&CastRecord> {
        if let Some(record) = self.cast_record(object_id) {
            return Some(record);
        }
        let record = self.continuous_effects.cast_records.get(&object_id)?;
        let just_resolved =
            entered_from_stack && record.is_spell() && self.battlefield.contains(&object_id);
        just_resolved.then_some(record)
    }

    /// Keeps the record of a spell that is being cast. No spell resolves
    /// while another is cast, so a spell record whose card is not on the
    /// stack belongs to a spell that is gone, and is dropped.
    pub(crate) fn record_cast(&mut self, object_id: ObjectId, mut record: CastRecord) {
        let stack = &self.stack;
        self.continuous_effects
            .cast_records
            .retain(|spell, record| !record.is_spell() || stack.contains(spell));
        if record.started_at == 0 {
            record.started_at = self.continuous_effects.take_timestamp();
        }
        // CR 400.7, 601.2a: the spell is the object the card became when
        // it was cast. The stack entry carries that identity.
        let started_at = record.started_at;
        self.continuous_effects
            .cast_records
            .insert(object_id, record);
        if let Some(entry) = self.stack.entry_mut(object_id) {
            entry.source_stay = Some(ZoneStay {
                zone: ZoneType::Stack,
                entered_at: started_at,
            });
        }
    }

    /// CR 608.3: the spell `object_id` just became a permanent. Returns its
    /// record. An object that enters any other way has none.
    pub(crate) fn permanent_cast_record(
        &mut self,
        object_id: ObjectId,
        entered_from_stack: bool,
    ) -> Option<CastRecord> {
        if !entered_from_stack {
            self.continuous_effects.cast_records.remove(&object_id);
            return None;
        }
        let epoch = self.objects.get(&object_id)?.zone_timestamp;
        let record = self.continuous_effects.cast_records.get_mut(&object_id)?;
        record.permanent_epoch = Some(epoch);
        Some(record.clone())
    }

    /// CR 709.3b: the mana cost of a split card on the stack, which is the
    /// cost of the halves that were cast. `None` for any other object.
    fn split_spell_cost(&self, object_id: ObjectId) -> Option<ManaCost> {
        let card = self.objects.get(&object_id)?;
        let record = self
            .cast_record(object_id)
            .filter(|record| record.is_spell())?;
        card.definition.casting.mode_cost(&record.modes)
    }

    /// CR 202.2, 709.3b, 709.4d: a split card on the stack has the colors of
    /// the halves that were cast. `None` for any other object.
    pub(super) fn split_spell_colors(&self, object_id: ObjectId) -> Option<Vec<Color>> {
        self.split_spell_cost(object_id).map(|cost| cost.colors())
    }

    /// CR 202.3: the mana value of an object. For a spell on the stack, X
    /// is the value chosen for it (CR 202.3e).
    pub fn mana_value(&self, object_id: ObjectId) -> u32 {
        let Some(cost) = self.split_spell_cost(object_id).or_else(|| {
            self.objects
                .get(&object_id)
                .and_then(|card| card.front_face().mana_cost.clone())
        }) else {
            return 0;
        };
        let x = match self.cast_record(object_id) {
            Some(record) if record.is_spell() => self.spell_x(record),
            _ => 0,
        };
        let x_symbols = cost
            .symbols
            .iter()
            .filter(|symbol| **symbol == ManaSymbol::X)
            .count();
        cost.mana_value() + x * u32::try_from(x_symbols).unwrap_or(u32::MAX)
    }

    /// CR 107.3a: X of a spell on the stack.
    fn spell_x(&self, record: &CastRecord) -> u32 {
        self.pitched_x(record.alternative, record.x, &record.exiled_cost_cards)
    }

    /// CR 107.3a: X of a spell cast with `x` announced. A spell cast by
    /// exiling a card with mana value X from the hand has the exiled card's
    /// mana value.
    pub(crate) fn pitched_x(
        &self,
        alternative: Option<AlternativeCostKind>,
        x: u32,
        exiled: &[ObjectId],
    ) -> u32 {
        if alternative != Some(AlternativeCostKind::Pitch) {
            return x;
        }
        let exiled: u32 = exiled.iter().map(|card_id| self.mana_value(*card_id)).sum();
        x + exiled
    }
}
