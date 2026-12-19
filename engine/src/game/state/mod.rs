use std::collections::{BTreeMap, BTreeSet};

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use super::card::{CardInstance, ObjectId, PlayerId, RegistryStamp};
use super::continuous::ContinuousEffects;
use super::event::PendingTrigger;
use super::keyword::Keyword;
use super::map_as_pairs;
use super::phases_and_steps::{BeginningStep, Phase};
use super::replacement::{PendingDamage, PendingZoneChange};
use super::stack::Stack;

mod attachments;
mod auras;
mod blocking;
mod choice;
mod clock;
mod combat;
mod damage;
mod damage_division;
mod destroy;
mod divided_damage;
mod emblems;
mod entered_counters;
mod event_log;
mod events;
mod exile_until_leaves;
mod face_down;
mod graveyard;
mod ninjutsu;
mod pass_until;
mod player;
mod priority;
mod protection;
mod resources;
mod sacrifice;
mod sagas;
mod simultaneous_entry;
mod targeting;
mod toolbox;
mod tracking;
mod turn;
mod zones;

pub use attachments::EQUIPMENT_SUBTYPE;
pub use blocking::MENACE_MINIMUM_BLOCKERS;
pub use choice::{
    AnswerContinuation, Continuation, DecisionAnswer, DecisionKind, PendingDecision,
    ResolutionCompletion, ResolutionContext,
};
pub use clock::{GameClock, TimeBank, Timestamp, Timing, LOBBY_IDLE_LIMIT};
pub use combat::{AttackTarget, AttackerInfo, BlockerInfo, CombatState};
pub(crate) use damage::LifelinkGain;
#[cfg(any(test, feature = "soak"))]
pub(crate) use damage_division::TRAMPLE_NEEDS_LETHAL_DAMAGE;
pub use event_log::{EventLog, LogEntry};
pub use exile_until_leaves::LinkedExile;
pub use face_down::is_face_down;
pub use pass_until::{PassStop, PassUntil};
pub use player::{Player, LETHAL_POISON_COUNTERS};
pub use priority::AutoPassMode;
pub use sagas::lore_counter;
pub use sagas::{LORE_PER_STEP, SAGA_SUBTYPE};
pub use simultaneous_entry::SimultaneousEntry;
pub use toolbox::ToolboxState;
#[cfg(test)]
pub(crate) use toolbox::RING_NAME;
pub use tracking::{Deflection, TurnTrackers, ZoneStay};
pub use zones::{PlayerZones, ZoneMove};

const FIRST_OBJECT_ID: ObjectId = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub game_id: String,
    pub name: String,
    pub status: GameStatus,
    pub players: Vec<Player>,
    /// The turn order set at game start. Elimination does not change it.
    pub starting_turn_order: Vec<PlayerId>,
    pub living_turn_order: Vec<PlayerId>,
    /// CR 102.1: index into `living_turn_order` of the active player.
    pub active_player_index: usize,
    /// CR 117: index into `living_turn_order` of the player with priority.
    pub priority_index: usize,
    /// CR 117.4: players who passed in succession since the last action. When
    /// every living player is in this set, the top of the stack resolves, or
    /// the step ends if the stack is empty.
    pub players_passed: BTreeSet<PlayerId>,
    /// CR 603.3: abilities that triggered and wait to go on the stack.
    pub pending_triggers: Vec<PendingTrigger>,
    /// CR 603.3b: the player who chose the order of the pending abilities
    /// they control.
    #[serde(default)]
    pub triggers_ordered_by: Option<PlayerId>,
    pub turn_number: u32,
    pub phase: Phase,
    /// CR 400.1
    pub player_zones: BTreeMap<PlayerId, PlayerZones>,
    /// CR 400.5: the battlefield is unordered.
    pub battlefield: BTreeSet<ObjectId>,
    /// CR 405
    pub stack: Stack,
    /// CR 400.5: exile is unordered.
    pub exile: BTreeSet<ObjectId>,
    /// CR 400.5: the command zone is unordered.
    pub command: BTreeSet<ObjectId>,
    pub objects: BTreeMap<ObjectId, CardInstance>,
    pub next_object_id: ObjectId,
    /// Seeded so that a replay of the same actions gives the same game.
    pub rng: ChaCha8Rng,
    pub action_count: u64,
    /// CR 305.2
    pub lands_played_this_turn: u32,
    /// CR 305.1: the land being played as the special action, from the
    /// land action until the land is on the battlefield. A land that waits
    /// in the hand for an entry choice keeps it until the choice is made.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub land_play: Option<ObjectId>,
    /// CR 613
    #[serde(default)]
    pub continuous_effects: ContinuousEffects,
    #[serde(default)]
    pub turn_trackers: TurnTrackers,
    pub combat: Option<CombatState>,
    /// CR 603.2: abilities that already triggered during the current
    /// action, keyed by source and ability index.
    #[serde(default, with = "map_as_pairs")]
    pub batch_triggers: BTreeMap<(ObjectId, usize), u64>,
    /// CR 603.6a: the permanents entering the battlefield together, while
    /// an effect puts them there one at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simultaneous_entry: Option<SimultaneousEntry>,
    /// CR 103.1: the player randomly chosen to decide who goes first.
    pub play_order_chooser: Option<PlayerId>,
    /// Games saved before the decision system have no pending decision.
    #[serde(default)]
    pub pending_decision: Option<PendingDecision>,
    /// Games saved before the event log start with an empty log.
    #[serde(default)]
    pub event_log: EventLog,
    /// Devourer of Destiny: cards revealed from opening hands.
    #[serde(default)]
    pub opening_hand_revealed: BTreeSet<ObjectId>,
    /// Players whose first upkeep has started.
    #[serde(default)]
    pub first_upkeeps_started: BTreeSet<PlayerId>,
    /// Games saved before the clock have no time limit.
    #[serde(default)]
    pub timing: Timing,
    /// CR 500.8: the combat phases that effects added after the current
    /// combat phase of this turn.
    #[serde(default)]
    pub additional_combat_phases: u32,
    /// CR 616.1: zone changes that wait for a player to choose which
    /// replacement effect applies. The first one is asked next.
    #[serde(default)]
    pub pending_zone_changes: Vec<PendingZoneChange>,
    /// CR 616.1: damage that waits for the affected player to choose which
    /// replacement or prevention effect applies. CR 101.4: the entry whose
    /// player comes next in APNAP order is asked next.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_damage: Vec<PendingDamage>,
    /// CR 113.7a: the source of the spell or ability whose effect is being
    /// applied, with the object that source was as the spell or ability
    /// went on the stack. Empty between effects.
    #[serde(skip)]
    pub(crate) resolving_source: Option<(ObjectId, ZoneStay)>,
    /// CR 610.3: cards exiled "until [a permanent] leaves the battlefield".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exiled_until_leaves: Vec<LinkedExile>,
    /// CR 701.54, 607.2a: the Ring of each player, and the cards exiled
    /// with a permanent.
    #[serde(default, skip_serializing_if = "ToolboxState::is_empty")]
    pub toolbox: ToolboxState,
    /// The card registry that wrote this state, if it stores cards by
    /// name.
    #[serde(default, skip_serializing_if = "RegistryStamp::is_omitted")]
    pub card_registry: RegistryStamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameStatus {
    WaitingForPlayers,
    ChoosingPlayOrder,
    ResolvingMulligans,
    InProgress,
    Finished,
}

impl GameState {
    pub fn new(
        game_id: impl Into<String>,
        name: impl Into<String>,
        players: Vec<Player>,
        rng_seed: u64,
    ) -> Self {
        let mut state = Self {
            game_id: game_id.into(),
            name: name.into(),
            status: GameStatus::WaitingForPlayers,
            players: vec![],
            starting_turn_order: vec![],
            living_turn_order: vec![],
            active_player_index: 0,
            priority_index: 0,
            players_passed: BTreeSet::new(),
            pending_triggers: vec![],
            triggers_ordered_by: None,
            turn_number: 0,
            phase: Phase::Beginning(BeginningStep::Untap),
            player_zones: BTreeMap::new(),
            battlefield: BTreeSet::new(),
            stack: Stack::default(),
            exile: BTreeSet::new(),
            command: BTreeSet::new(),
            objects: BTreeMap::new(),
            next_object_id: FIRST_OBJECT_ID,
            rng: ChaCha8Rng::seed_from_u64(rng_seed),
            action_count: 0,
            lands_played_this_turn: 0,
            land_play: None,
            continuous_effects: ContinuousEffects::default(),
            turn_trackers: TurnTrackers::default(),
            combat: None,
            play_order_chooser: None,
            pending_decision: None,
            event_log: EventLog::default(),
            batch_triggers: BTreeMap::new(),
            simultaneous_entry: None,
            opening_hand_revealed: BTreeSet::new(),
            first_upkeeps_started: BTreeSet::new(),
            timing: Timing::default(),
            additional_combat_phases: 0,
            pending_zone_changes: vec![],
            pending_damage: vec![],
            resolving_source: None,
            exiled_until_leaves: vec![],
            toolbox: ToolboxState::default(),
            card_registry: RegistryStamp::default(),
        };
        for player in players {
            state.add_player(player);
        }
        state
    }

    pub fn new_object_id(&mut self) -> ObjectId {
        let id = self.next_object_id;
        self.next_object_id += 1;
        id
    }

    pub fn record_action(&mut self) {
        self.action_count += 1;
        // CR 305.2: only the active player can play lands during their turn.
        // The land action increments `lands_played_this_turn` before it
        // records the action.
        let active = self.active_player().id.clone();
        if self.turn_trackers.lands_played_by(&active) < self.lands_played_this_turn {
            self.turn_trackers
                .lands_played
                .insert(active, self.lands_played_this_turn);
        }
    }

    /// CR 305.1: whether `player_id` played a land this turn. The land
    /// action counts the land before `record_action` copies the count to
    /// the trackers.
    pub(crate) fn played_land_this_turn(&self, player_id: &str) -> bool {
        self.turn_trackers.lands_played_by(player_id) > 0
            || (self.active_player().id == player_id && self.lands_played_this_turn > 0)
    }

    pub(crate) fn record_spell_cast(&mut self, player_id: &str, is_creature: bool) {
        self.turn_trackers.record_spell_cast(player_id, is_creature);
    }

    /// CR 702.8a: a card with flash can be cast any time an instant could.
    pub fn has_flash(&self, object_id: ObjectId) -> bool {
        self.has_effective_keyword(object_id, &Keyword::Flash)
    }

    /// CR 702.10b: a creature with haste can attack immediately.
    #[cfg(test)]
    pub fn has_haste(&self, object_id: ObjectId) -> bool {
        self.has_effective_keyword(object_id, &Keyword::Haste)
    }
}

#[cfg(any(test, feature = "test-support"))]
pub mod tests_helper;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_clock;
#[cfg(test)]
mod tests_combat_damage;
#[cfg(test)]
mod tests_damage;
#[cfg(test)]
mod tests_damage_pipeline;
#[cfg(test)]
mod tests_equipment_protection;
#[cfg(test)]
mod tests_event_log;
#[cfg(test)]
mod tests_events;
#[cfg(test)]
mod tests_exile_until_leaves;
#[cfg(test)]
mod tests_player;
#[cfg(test)]
mod tests_resources;
#[cfg(test)]
mod tests_sacrifice;
#[cfg(test)]
mod tests_sagas;
#[cfg(test)]
mod tests_toolbox;
#[cfg(test)]
mod tests_tracking;
#[cfg(test)]
mod tests_turn_log_level;
#[cfg(test)]
mod tests_untap_step;
#[cfg(test)]
mod tests_zones;
