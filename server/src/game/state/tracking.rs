use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::event::GameEvent;
use crate::game::mana::Color;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// CR 500 and 514: facts about the current turn and step that cards check.
/// Turn facts are reset in the cleanup step and when the next turn begins.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TurnTrackers {
    #[serde(default)]
    pub lands_played: BTreeMap<PlayerId, u32>,
    #[serde(default)]
    pub creatures_cast: BTreeMap<PlayerId, u32>,
    #[serde(default)]
    pub spells_cast: BTreeMap<PlayerId, u32>,
    #[serde(default)]
    pub life_gained: BTreeMap<PlayerId, u32>,
    #[serde(default)]
    pub creatures_left_battlefield: BTreeSet<ObjectId>,
    #[serde(default)]
    pub permanents_left_battlefield: BTreeSet<ObjectId>,
    /// CR 603.10a: whether each object was a creature as it last left the
    /// battlefield this turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left_battlefield_as_creature: BTreeMap<ObjectId, bool>,
    /// CR 500.1: each step is separate. This is reset at every step change.
    #[serde(default)]
    pub cards_drawn_this_step: BTreeMap<PlayerId, u32>,
    /// CR 606.3: planeswalkers whose loyalty ability was activated this
    /// turn, keyed to the timestamp of their entry so a planeswalker that
    /// left and returned is a new object (CR 400.7).
    #[serde(default)]
    pub loyalty_activated_at: BTreeMap<ObjectId, u64>,
    /// Permanents that entered the battlefield this turn, keyed to the
    /// timestamp of that entry so a permanent that left and returned is a
    /// new object (CR 400.7).
    #[serde(default)]
    pub permanents_entered_battlefield: BTreeMap<ObjectId, u64>,
    /// CR 601.2h: the power of the creature tapped for the most recent
    /// ability cost, by the source of that ability.
    #[serde(default)]
    pub last_cost_tapped_power: BTreeMap<ObjectId, u32>,
    /// Revolt (CR 207.2c): how many permanents left the battlefield under
    /// each player's control this turn.
    #[serde(default)]
    pub permanents_left_under: BTreeMap<PlayerId, u32>,
    /// CR 119.3: the life each player lost this turn.
    #[serde(default)]
    pub life_lost: BTreeMap<PlayerId, u32>,
    /// CR 508.1: how many times each creature was declared as an attacker
    /// this turn.
    #[serde(default)]
    pub attacks_declared: BTreeMap<ObjectId, u32>,
    /// CR 121.1: the cards each player has drawn this turn.
    #[serde(default)]
    pub cards_drawn_this_turn: BTreeMap<PlayerId, u32>,
    /// The instant and sorcery spells each player has cast this turn.
    #[serde(default)]
    pub instants_and_sorceries_cast: BTreeMap<PlayerId, u32>,
    /// CR 702.40a: the number of spells cast before each storm spell this
    /// turn.
    #[serde(default)]
    pub storm_counts: Vec<u32>,
    /// CR 105.2: the colors among the spells each player has cast this
    /// turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spell_colors_cast: BTreeMap<PlayerId, Vec<Color>>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub once_per_turn_triggers: BTreeSet<(ObjectId, usize)>,
    /// Landfall (CR 207.2c): how many lands entered the battlefield under
    /// each player's control this turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lands_entered: BTreeMap<PlayerId, u32>,
    /// CR 120.2b: the noncombat damage dealt to each player this turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub noncombat_damage_dealt: BTreeMap<PlayerId, u32>,
    /// CR 119.7: the players who can't gain life this turn.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub cant_gain_life: BTreeSet<PlayerId>,
    /// CR 615.1: the prevention effects that wait for a source to deal
    /// damage this turn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deflections: Vec<Deflection>,
    /// CR 113.7a: the timestamp of the stay on the battlefield that each
    /// object last ended this turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub left_battlefield_at: BTreeMap<ObjectId, u64>,
}

/// CR 615.1, 609.7: the next damage `source` would deal to `player` this
/// turn is prevented, and `deflector` deals that much damage to the
/// controller of `source`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deflection {
    pub player: PlayerId,
    pub source: ObjectId,
    pub deflector: ObjectId,
    /// CR 609.7a, 400.7: the object `source` was as the player chose it.
    /// CR 400.7c: once a chosen permanent spell resolves, this is the
    /// permanent it became. A game saved before this field existed has
    /// none, and so does a source that was in no zone. Such a shield
    /// compares the id alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<ZoneStay>,
}

/// CR 400.7: one stay of an object in a zone. The object is a new one once
/// it moves, and `entered_at` is the timestamp it got as it entered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneStay {
    pub zone: ZoneType,
    pub entered_at: u64,
}

impl ZoneStay {
    fn is_permanent_or_spell(self) -> bool {
        matches!(self.zone, ZoneType::Battlefield | ZoneType::Stack)
    }
}

impl TurnTrackers {
    pub fn reset_for_new_turn(&mut self) {
        self.lands_played.clear();
        self.creatures_cast.clear();
        self.spells_cast.clear();
        self.life_gained.clear();
        self.creatures_left_battlefield.clear();
        self.permanents_left_battlefield.clear();
        self.left_battlefield_as_creature.clear();
        self.cards_drawn_this_step.clear();
        self.loyalty_activated_at.clear();
        self.permanents_entered_battlefield.clear();
        self.last_cost_tapped_power.clear();
        self.permanents_left_under.clear();
        self.life_lost.clear();
        self.attacks_declared.clear();
        self.cards_drawn_this_turn.clear();
        self.instants_and_sorceries_cast.clear();
        self.storm_counts.clear();
        self.spell_colors_cast.clear();
        self.once_per_turn_triggers.clear();
        self.lands_entered.clear();
        self.noncombat_damage_dealt.clear();
        self.cant_gain_life.clear();
        self.deflections.clear();
        self.left_battlefield_at.clear();
    }

    pub fn start_step(&mut self) {
        self.cards_drawn_this_step.clear();
    }

    fn increment(counter: &mut BTreeMap<PlayerId, u32>, player_id: &str) {
        *counter.entry(player_id.to_string()).or_insert(0) += 1;
    }

    pub fn record_spell_colors(&mut self, player_id: &str, colors: &[Color]) {
        let recorded = self
            .spell_colors_cast
            .entry(player_id.to_string())
            .or_default();
        for color in colors {
            if !recorded.contains(color) {
                recorded.push(*color);
            }
        }
    }

    pub fn cast_spell_of_color(&self, player_id: &str, colors: &[Color]) -> bool {
        self.spell_colors_cast
            .get(player_id)
            .is_some_and(|cast| cast.iter().any(|color| colors.contains(color)))
    }

    pub fn record_spell_cast(&mut self, player_id: &str, is_creature: bool) {
        Self::increment(&mut self.spells_cast, player_id);
        if is_creature {
            Self::increment(&mut self.creatures_cast, player_id);
        }
    }

    pub fn record_storm_count(&mut self, spells_before: u32) {
        self.storm_counts.push(spells_before);
    }

    pub fn record_instant_or_sorcery_cast(&mut self, player_id: &str) {
        Self::increment(&mut self.instants_and_sorceries_cast, player_id);
    }

    pub fn instants_and_sorceries_cast_by(&self, player_id: &str) -> u32 {
        self.instants_and_sorceries_cast
            .get(player_id)
            .copied()
            .unwrap_or(0)
    }

    pub fn record_life_gained(&mut self, player_id: &str, amount: u32) {
        *self.life_gained.entry(player_id.to_string()).or_insert(0) += amount;
    }

    pub fn record_life_lost(&mut self, player_id: &str, amount: u32) {
        *self.life_lost.entry(player_id.to_string()).or_insert(0) += amount;
    }

    pub fn record_land_entered(&mut self, controller: &str) {
        Self::increment(&mut self.lands_entered, controller);
    }
    pub fn lands_entered_under(&self, player_id: &str) -> u32 {
        self.lands_entered.get(player_id).copied().unwrap_or(0)
    }
    pub fn record_noncombat_damage(&mut self, player_id: &str, amount: u32) {
        *self
            .noncombat_damage_dealt
            .entry(player_id.to_string())
            .or_insert(0) += amount;
    }
    /// The spells the player has cast this turn that were not creature
    /// spells.
    pub fn noncreature_spells_cast_by(&self, player_id: &str) -> u32 {
        let creatures = self.creatures_cast.get(player_id).copied().unwrap_or(0);
        self.spells_cast_by(player_id).saturating_sub(creatures)
    }
    pub fn record_permanent_left(&mut self, controller: &str) {
        Self::increment(&mut self.permanents_left_under, controller);
    }

    /// Returns how many times the creature has now attacked this turn.
    pub fn record_attack(&mut self, attacker: ObjectId) -> u32 {
        let count = self.attacks_declared.entry(attacker).or_insert(0);
        *count += 1;
        *count
    }

    pub fn record_card_drawn(&mut self, player_id: &str) {
        Self::increment(&mut self.cards_drawn_this_step, player_id);
        Self::increment(&mut self.cards_drawn_this_turn, player_id);
    }

    pub fn cards_drawn_this_turn_by(&self, player_id: &str) -> u32 {
        self.cards_drawn_this_turn
            .get(player_id)
            .copied()
            .unwrap_or(0)
    }

    pub fn lands_played_by(&self, player_id: &str) -> u32 {
        self.lands_played.get(player_id).copied().unwrap_or(0)
    }

    #[cfg(test)]
    pub fn creatures_cast_by(&self, player_id: &str) -> u32 {
        self.creatures_cast.get(player_id).copied().unwrap_or(0)
    }

    pub fn spells_cast_by(&self, player_id: &str) -> u32 {
        self.spells_cast.get(player_id).copied().unwrap_or(0)
    }

    pub fn life_gained_by(&self, player_id: &str) -> u32 {
        self.life_gained.get(player_id).copied().unwrap_or(0)
    }

    pub fn cards_drawn_this_step_by(&self, player_id: &str) -> u32 {
        self.cards_drawn_this_step
            .get(player_id)
            .copied()
            .unwrap_or(0)
    }
}

impl GameState {
    /// Landfall (CR 207.2c): counts a land that entered the battlefield
    /// for the player who controls it as it enters.
    pub(crate) fn record_land_entry(&mut self, event: &GameEvent) {
        let GameEvent::ZoneChange {
            object_id,
            to: ZoneType::Battlefield,
            controller,
            ..
        } = event
        else {
            return;
        };
        let is_land = self
            .effective_card(*object_id)
            .is_some_and(|card| card.card_types.contains(&CardType::Land));
        if is_land {
            self.turn_trackers.record_land_entered(controller);
        }
    }
    /// CR 120.2b: the noncombat damage dealt this turn to the opponents of
    /// the player.
    pub fn noncombat_damage_to_opponents_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers
            .noncombat_damage_dealt
            .iter()
            .filter(|(damaged, _)| damaged.as_str() != player_id)
            .map(|(_, amount)| *amount)
            .sum()
    }
    /// CR 615.8: the index of the prevention effect that applies to the
    /// damage `source` would deal to `player_id` as the object `dealt_as`.
    pub(crate) fn deflection_index(
        &self,
        player_id: &str,
        source: ObjectId,
        dealt_as: Option<ZoneStay>,
    ) -> Option<usize> {
        self.turn_trackers.deflections.iter().position(|shield| {
            shield.player == player_id
                && shield.source == source
                && self.shield_names(shield, dealt_as)
        })
    }

    /// CR 400.7: whether the source is still the object the player chose.
    fn shield_names(&self, shield: &Deflection, dealt_as: Option<ZoneStay>) -> bool {
        let Some(chosen) = shield.chosen else {
            return true;
        };
        if Some(chosen) == dealt_as {
            return true;
        }
        // CR 400.7c: a shield on a permanent spell applies to the
        // permanent that spell became. A game saved before the shield
        // followed the spell relies on the cast's start.
        let permanent = dealt_as
            .filter(|stay| chosen.zone == ZoneType::Stack && stay.zone == ZoneType::Battlefield);
        permanent.is_some_and(|permanent| {
            self.cast_became_permanent_at(shield.source, chosen.entered_at, permanent.entered_at)
        })
    }

    pub(crate) fn zone_stay(&self, object_id: ObjectId) -> Option<ZoneStay> {
        let (zone, _) = self.find_zone(object_id)?;
        // CR 601.2a: a spell's stay is the cast that put it on the stack.
        if zone == ZoneType::Stack {
            if let Some(stay) = self
                .stack
                .entry(object_id)
                .and_then(|entry| entry.source_stay)
            {
                return Some(stay);
            }
        }
        let card = self.objects.get(&object_id)?;
        Some(ZoneStay {
            zone,
            entered_at: card.zone_timestamp,
        })
    }

    /// CR 609.7a, 113.7a: the object that `object_id` names as a source of
    /// damage. A permanent or a spell is that object. A card anywhere else
    /// is the object that an ability on the stack has as its source, or
    /// the permanent it last was this turn.
    pub(crate) fn stay_as_source(&self, object_id: ObjectId) -> Option<ZoneStay> {
        let now = self.zone_stay(object_id);
        if now.is_some_and(ZoneStay::is_permanent_or_spell) {
            return now;
        }
        self.stack
            .ability_source_stay(object_id)
            .or_else(|| self.last_battlefield_stay(object_id))
            .or(now)
    }

    /// CR 113.7a: the object that `object_id` is as the source of an
    /// ability that goes on the stack now. A source that left the
    /// battlefield this turn is the permanent it last was.
    pub(crate) fn stay_as_ability_source(&self, object_id: ObjectId) -> Option<ZoneStay> {
        let now = self.zone_stay(object_id);
        if now.is_some_and(ZoneStay::is_permanent_or_spell) {
            return now;
        }
        self.last_battlefield_stay(object_id).or(now)
    }

    /// CR 113.7a: the object that deals the damage of `source` now. The
    /// resolving spell or ability deals damage with its source as that
    /// source was when it went on the stack.
    pub(crate) fn damage_source_stay(&self, source: ObjectId) -> Option<ZoneStay> {
        self.resolving_source
            .filter(|(resolving, _)| *resolving == source)
            .map(|(_, stay)| stay)
            .or_else(|| self.stay_as_source(source))
    }

    fn last_battlefield_stay(&self, object_id: ObjectId) -> Option<ZoneStay> {
        self.turn_trackers
            .left_battlefield_at
            .get(&object_id)
            .map(|entered_at| ZoneStay {
                zone: ZoneType::Battlefield,
                entered_at: *entered_at,
            })
    }

    /// CR 400.7c, 609.7a: a prevention effect that applies to the damage of
    /// the permanent spell `spell` applies to the damage of `permanent`,
    /// which that spell became.
    pub(crate) fn shields_follow_spell(
        &mut self,
        object_id: ObjectId,
        spell: ZoneStay,
        permanent: ZoneStay,
    ) {
        self.turn_trackers
            .deflections
            .iter_mut()
            .filter(|shield| shield.source == object_id && shield.chosen == Some(spell))
            .for_each(|shield| shield.chosen = Some(permanent));
    }

    /// Spells the player has cast this turn.
    pub fn spells_cast_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers.spells_cast_by(player_id)
    }

    /// Life the player has gained this turn.
    pub fn life_gained_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers.life_gained_by(player_id)
    }

    /// Whether this permanent entered the battlefield this turn and has
    /// stayed there since.
    pub fn entered_battlefield_this_turn(&self, object_id: ObjectId) -> bool {
        self.turn_trackers
            .permanents_entered_battlefield
            .get(&object_id)
            .is_some_and(|timestamp| {
                self.objects
                    .get(&object_id)
                    .is_some_and(|card| card.zone_timestamp == *timestamp)
            })
    }
}
