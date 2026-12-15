use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};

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
    /// CR 500.1: each step is separate. This is reset at every step change.
    #[serde(default)]
    pub cards_drawn_this_step: BTreeMap<PlayerId, u32>,
    /// CR 606.3: planeswalkers whose loyalty ability was activated this
    /// turn.
    #[serde(default)]
    pub loyalty_activated: BTreeSet<ObjectId>,
    /// CR 111.6: tokens that entered the battlefield this turn, keyed to
    /// the timestamp of that entry so a token that left and returned is a
    /// new object.
    #[serde(default)]
    pub tokens_entered_battlefield: BTreeMap<ObjectId, u64>,
}

impl TurnTrackers {
    pub fn reset_for_new_turn(&mut self) {
        self.lands_played.clear();
        self.creatures_cast.clear();
        self.spells_cast.clear();
        self.life_gained.clear();
        self.creatures_left_battlefield.clear();
        self.permanents_left_battlefield.clear();
        self.cards_drawn_this_step.clear();
        self.loyalty_activated.clear();
        self.tokens_entered_battlefield.clear();
    }

    pub fn start_step(&mut self) {
        self.cards_drawn_this_step.clear();
    }

    fn increment(counter: &mut BTreeMap<PlayerId, u32>, player_id: &str) {
        *counter.entry(player_id.to_string()).or_insert(0) += 1;
    }

    pub fn record_spell_cast(&mut self, player_id: &str, is_creature: bool) {
        Self::increment(&mut self.spells_cast, player_id);
        if is_creature {
            Self::increment(&mut self.creatures_cast, player_id);
        }
    }

    pub fn record_life_gained(&mut self, player_id: &str, amount: u32) {
        *self.life_gained.entry(player_id.to_string()).or_insert(0) += amount;
    }

    pub fn record_card_drawn(&mut self, player_id: &str) {
        Self::increment(&mut self.cards_drawn_this_step, player_id);
    }

    pub fn lands_played_by(&self, player_id: &str) -> u32 {
        self.lands_played.get(player_id).copied().unwrap_or(0)
    }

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

    pub fn total_lands_played(&self) -> u32 {
        self.lands_played.values().sum()
    }

    pub fn total_creatures_cast(&self) -> u32 {
        self.creatures_cast.values().sum()
    }

    pub fn total_spells_cast(&self) -> u32 {
        self.spells_cast.values().sum()
    }
}

impl crate::game::state::GameState {
    /// CR 305.2: lands the player has played this turn.
    pub fn lands_played_this_turn_by(&self, player_id: &str) -> u32 {
        self.turn_trackers.lands_played_by(player_id)
    }

    /// Creature spells the player has cast this turn.
    pub fn creatures_cast_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers.creatures_cast_by(player_id)
    }

    /// Spells the player has cast this turn.
    pub fn spells_cast_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers.spells_cast_by(player_id)
    }

    /// Life the player has gained this turn.
    pub fn life_gained_this_turn(&self, player_id: &str) -> u32 {
        self.turn_trackers.life_gained_by(player_id)
    }

    /// Cards the player has drawn in the current step.
    pub fn cards_drawn_this_step(&self, player_id: &str) -> u32 {
        self.turn_trackers.cards_drawn_this_step_by(player_id)
    }

    /// CR 700.4: whether this creature left the battlefield this turn.
    pub fn creature_left_battlefield_this_turn(&self, object_id: ObjectId) -> bool {
        self.turn_trackers
            .creatures_left_battlefield
            .contains(&object_id)
    }

    pub fn total_lands_played_this_turn(&self) -> u32 {
        self.turn_trackers.total_lands_played()
    }

    pub fn total_creatures_cast_this_turn(&self) -> u32 {
        self.turn_trackers.total_creatures_cast()
    }

    pub fn total_spells_cast_this_turn(&self) -> u32 {
        self.turn_trackers.total_spells_cast()
    }

    /// CR 701.20a: whether a permanent left the battlefield this turn, the
    /// condition for revolt.
    pub fn permanent_left_battlefield_this_turn(&self, object_id: ObjectId) -> bool {
        self.turn_trackers
            .permanents_left_battlefield
            .contains(&object_id)
    }

    /// CR 111.6: whether this token entered the battlefield this turn and
    /// has stayed there.
    pub fn token_entered_this_turn(&self, object_id: ObjectId) -> bool {
        self.turn_trackers
            .tokens_entered_battlefield
            .get(&object_id)
            .is_some_and(|timestamp| {
                self.objects
                    .get(&object_id)
                    .is_some_and(|card| card.zone_timestamp == *timestamp)
            })
    }
}
