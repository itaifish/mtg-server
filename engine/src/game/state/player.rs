use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::game::card::{ObjectId, PlayerId};
use crate::game::mana::ManaPool;

use super::priority::AutoPassMode;
use super::zones::PlayerZones;
use super::{GameState, GameStatus};

/// CR 103.4
pub const STARTING_LIFE_TOTAL: i32 = 20;
/// CR 704.5c
pub const LETHAL_POISON_COUNTERS: u32 = 10;
/// CR 402.2
pub const DEFAULT_MAXIMUM_HAND_SIZE: u32 = 7;
const LAST_PLAYER_STANDING: usize = 1;

fn default_maximum_hand_size() -> Option<u32> {
    Some(DEFAULT_MAXIMUM_HAND_SIZE)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub life_total: i32,
    /// CR 104.3a
    pub has_lost: bool,
    /// CR 704.5c
    pub poison_counters: u32,
    pub pregame: PregameInfo,
    /// CR 106.4: empties at the end of each step and phase.
    pub mana_pool: ManaPool,
    pub auto_pass: AutoPassMode,
    /// CR 107.14
    pub energy: u32,
    /// CR 704.5b: a draw from an empty library makes the player lose at the
    /// next state-based action check.
    #[serde(default)]
    pub drew_from_empty_library: bool,
    /// CR 402.2: `None` when an effect says the player has no maximum hand
    /// size.
    #[serde(default = "default_maximum_hand_size")]
    pub maximum_hand_size: Option<u32>,
    /// CR 702.131c: the city's blessing lasts for the rest of the game.
    #[serde(default)]
    pub city_blessing: bool,
    /// CR 104.3e: an effect says the player loses the game. The player
    /// loses at the next state-based action check.
    #[serde(default, skip_serializing_if = "is_false")]
    pub lost_to_effect: bool,
    /// CR 104.3a
    #[serde(default, skip_serializing_if = "is_false")]
    pub conceded: bool,
    /// The server plays this seat. No person holds a token for it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bot: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// Lobby and mulligan state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PregameInfo {
    pub ready: bool,
    pub mulligan_count: u32,
    pub has_kept: bool,
    /// CR 103.5: the cards that were in the hand when the player kept it.
    #[serde(default)]
    pub opening_hand: BTreeSet<ObjectId>,
}

impl Player {
    pub fn new(id: impl Into<PlayerId>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            life_total: STARTING_LIFE_TOTAL,
            has_lost: false,
            poison_counters: 0,
            pregame: PregameInfo::default(),
            mana_pool: ManaPool::default(),
            auto_pass: AutoPassMode::None,
            energy: 0,
            drew_from_empty_library: false,
            maximum_hand_size: default_maximum_hand_size(),
            city_blessing: false,
            lost_to_effect: false,
            conceded: false,
            bot: false,
        }
    }

    /// A seat the server plays.
    pub fn bot(id: impl Into<PlayerId>, name: impl Into<String>) -> Self {
        Self {
            bot: true,
            ..Self::new(id, name)
        }
    }
}

impl GameState {
    /// Seats a player at the end of the turn order with empty zones.
    pub fn add_player(&mut self, player: Player) {
        self.starting_turn_order.push(player.id.clone());
        self.living_turn_order.push(player.id.clone());
        self.player_zones
            .insert(player.id.clone(), PlayerZones::default());
        self.players.push(player);
    }

    /// Removes a player and every object that player owns, as if the player
    /// had never joined. For a player who loses during the game, use
    /// `eliminate_player`.
    pub fn remove_player(&mut self, player_id: &str) {
        self.players.retain(|p| p.id != player_id);
        self.starting_turn_order.retain(|id| id != player_id);
        self.living_turn_order.retain(|id| id != player_id);
        self.remove_objects_owned_by(player_id);
        self.player_zones.remove(player_id);
    }

    pub fn get_player(&self, player_id: &str) -> Option<&Player> {
        self.players.iter().find(|p| p.id == player_id)
    }

    pub fn get_player_mut(&mut self, player_id: &str) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.id == player_id)
    }

    pub fn has_player(&self, player_id: &str) -> bool {
        self.get_player(player_id).is_some()
    }

    /// CR 102.1
    pub fn active_player(&self) -> &Player {
        let id = &self.living_turn_order[self.active_player_index];
        self.get_player(id).expect("active player must exist")
    }

    /// CR 800.4a: when a player leaves the game, all objects owned by that
    /// player leave the game.
    pub fn eliminate_player(&mut self, player_id: &str) {
        self.eliminate_players(&[player_id.to_string()]);
    }

    /// CR 800.4a: the players leave the game together, and the objects
    /// they are the owner of leave with them. CR 104.1, 104.2a: when at most
    /// one player is left, the game ends at once instead, so the cards of
    /// the players who lost stay where they are.
    pub fn eliminate_players(&mut self, player_ids: &[PlayerId]) {
        for player_id in player_ids {
            if let Some(player) = self.get_player_mut(player_id) {
                player.has_lost = true;
            }
        }

        self.living_turn_order.retain(|id| !player_ids.contains(id));

        if !self.living_turn_order.is_empty() {
            self.active_player_index %= self.living_turn_order.len();
            self.priority_index %= self.living_turn_order.len();
        }

        if self.alive_count() <= LAST_PLAYER_STANDING {
            return;
        }

        // TODO: handle controlled-but-not-owned permanents via SBA
        for player_id in player_ids {
            self.remove_objects_owned_by(player_id);
            self.player_zones.remove(player_id);
        }
    }

    pub fn alive_count(&self) -> usize {
        self.living_turn_order.len()
    }

    /// CR 104.1, 104.2a: the game ends at once when at most one player is
    /// left, so no decision, replacement choice or triggered ability waits
    /// on a player after that. Returns whether this call ended the game.
    pub(crate) fn end_game_if_decided(&mut self) -> bool {
        if self.status == GameStatus::Finished || self.alive_count() > LAST_PLAYER_STANDING {
            return false;
        }
        self.status = GameStatus::Finished;
        self.pending_decision = None;
        self.pending_zone_changes.clear();
        self.pending_damage.clear();
        self.land_play = None;
        self.finish_simultaneous_entry();
        self.pending_triggers.clear();
        self.triggers_ordered_by = None;
        true
    }

    fn remove_objects_owned_by(&mut self, player_id: &str) {
        let owned_ids: Vec<ObjectId> = self
            .objects
            .iter()
            .filter(|(_, card)| card.owner == player_id)
            .map(|(&id, _)| id)
            .collect();

        for id in owned_ids {
            if self.battlefield.contains(&id) {
                self.turn_trackers.permanents_left_battlefield.insert(id);
                if self
                    .effective_card(id)
                    .is_some_and(|card| card.is_creature())
                {
                    self.turn_trackers.creatures_left_battlefield.insert(id);
                }
            }
            self.remove_from_current_zone(id);
            self.objects.remove(&id);
        }
    }
}
