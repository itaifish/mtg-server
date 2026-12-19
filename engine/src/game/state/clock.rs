use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::game::card::PlayerId;
use crate::game::phases_and_steps::{CombatStep, Phase};

use super::{GameState, GameStatus};

const MILLIS_PER_MINUTE: u64 = 60_000;
/// A game that has not started is deleted once nobody has changed it for
/// this long.
pub const LOBBY_IDLE_LIMIT: Duration = Duration::from_secs(30 * 60);

/// Milliseconds since the Unix epoch. The engine never reads the wall clock.
/// The request handler reads it once and passes the value in, and the action
/// log stores it, so a replay charges the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Timestamp(u64);

impl Timestamp {
    #[cfg(any(test, feature = "test-support"))]
    pub const fn from_millis(millis: u64) -> Self {
        Self(millis)
    }

    pub const fn as_millis(self) -> u64 {
        self.0
    }

    /// Zero when `earlier` is later than `self`, which happens when two
    /// servers disagree about the time.
    fn millis_since(self, earlier: Self) -> u64 {
        self.0.saturating_sub(earlier.0)
    }
}

impl From<SystemTime> for Timestamp {
    fn from(time: SystemTime) -> Self {
        let since_epoch = time.duration_since(UNIX_EPOCH).unwrap_or_default();
        Self(u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX))
    }
}

/// The time each player gets for the whole game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeBank {
    Ten,
    TwentyFive,
    Fifty,
}

impl TimeBank {
    const fn minutes(self) -> u64 {
        match self {
            Self::Ten => 10,
            Self::TwentyFive => 25,
            Self::Fifty => 50,
        }
    }

    pub const fn millis(self) -> u64 {
        self.minutes() * MILLIS_PER_MINUTE
    }
}

/// A chess clock: time runs only for the player the game waits on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameClock {
    pub bank_millis: u64,
    /// A player with no entry has the whole bank left.
    pub remaining_millis: BTreeMap<PlayerId, u64>,
    /// `None` until the game starts.
    pub charged_at: Option<Timestamp>,
    pub timed_out: Option<PlayerId>,
}

impl GameClock {
    pub fn new(bank: TimeBank) -> Self {
        Self {
            bank_millis: bank.millis(),
            remaining_millis: BTreeMap::new(),
            charged_at: None,
            timed_out: None,
        }
    }

    fn remaining(&self, player_id: &str) -> u64 {
        self.remaining_millis
            .get(player_id)
            .copied()
            .unwrap_or(self.bank_millis)
    }

    fn uncharged_millis(&self, now: Timestamp) -> u64 {
        self.charged_at.map_or(0, |at| now.millis_since(at))
    }
}

/// Everything in a game that depends on the time of day.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Timing {
    /// `None` when the game has no time limit.
    pub clock: Option<GameClock>,
    /// The last change to the game before it started.
    pub lobby_changed_at: Option<Timestamp>,
}

/// The clock as a client shows it at one moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClockReading {
    /// In seating order.
    pub remaining_millis: Vec<(PlayerId, u64)>,
    pub running: Option<PlayerId>,
    pub timed_out: Option<PlayerId>,
}

impl GameState {
    fn awaits_start(&self) -> bool {
        !matches!(self.status, GameStatus::InProgress | GameStatus::Finished)
    }

    /// CR 509.1: the defending player declares blockers before any player
    /// receives priority, so the game waits on that player.
    fn undeclared_blocker(&self) -> Option<&PlayerId> {
        let combat = self.combat.as_ref()?;
        let waits = matches!(self.phase, Phase::Combat(CombatStep::DeclareBlockers))
            && !combat.attackers.is_empty()
            && !combat.blockers_declared;
        if !waits {
            return None;
        }
        let attacker = self.living_turn_order.get(self.active_player_index)?;
        self.living_turn_order
            .iter()
            .find(|id| *id != attacker && !combat.blockers_declared_by.contains(*id))
    }

    /// The player the game waits on: the one who must answer a pending
    /// decision, else the one who must declare blockers, else the one with
    /// priority (CR 117). The active player declares attackers while holding
    /// priority (CR 508.1), so that case needs no rule here.
    pub fn player_to_act(&self) -> Option<&PlayerId> {
        if self.status != GameStatus::InProgress {
            return None;
        }
        if let Some(decision) = &self.pending_decision {
            return Some(&decision.player_id);
        }
        self.undeclared_blocker()
            .or_else(|| self.living_turn_order.get(self.priority_index))
    }

    /// Takes the time since the last charge from the player the game waits
    /// on. Runs before an action changes who that is, and once more after
    /// it, so that the clock starts with the action that starts the game.
    pub fn charge_clock(&mut self, now: Timestamp) {
        let Some(runner) = self.player_to_act().cloned() else {
            return;
        };
        let Some(clock) = &mut self.timing.clock else {
            return;
        };
        let left = clock
            .remaining(&runner)
            .saturating_sub(clock.uncharged_millis(now));
        clock.remaining_millis.insert(runner, left);
        clock.charged_at = Some(clock.charged_at.map_or(now, |at| at.max(now)));
    }

    /// The clock at `now`, without changing the stored clock.
    pub fn clock_reading(&self, now: Timestamp) -> Option<ClockReading> {
        let clock = self.timing.clock.as_ref()?;
        let running = self.player_to_act();
        let remaining_millis = self
            .players
            .iter()
            .map(|player| {
                let stored = clock.remaining(&player.id);
                let left = if running == Some(&player.id) {
                    stored.saturating_sub(clock.uncharged_millis(now))
                } else {
                    stored
                };
                (player.id.clone(), left)
            })
            .collect();
        Some(ClockReading {
            remaining_millis,
            running: running.cloned(),
            timed_out: clock.timed_out.clone(),
        })
    }

    /// The player the game waits on, if that player has no time left at
    /// `now`.
    pub fn out_of_time(&self, now: Timestamp) -> Option<&PlayerId> {
        let clock = self.timing.clock.as_ref()?;
        let runner = self.player_to_act()?;
        (clock.remaining(runner) <= clock.uncharged_millis(now)).then_some(runner)
    }

    /// Marks `player_id` as the player whose time ran out.
    pub fn record_time_out(&mut self, player_id: &str) {
        if let Some(clock) = &mut self.timing.clock {
            clock.remaining_millis.insert(player_id.to_string(), 0);
            clock.timed_out = Some(player_id.to_string());
        }
    }

    /// Records a change to a game that has not started.
    pub fn touch_lobby(&mut self, now: Timestamp) {
        if self.awaits_start() {
            self.timing.lobby_changed_at = Some(now);
        }
    }

    /// Whether the game never started and nobody has changed it within
    /// `LOBBY_IDLE_LIMIT`. A game saved before lobbies recorded their changes
    /// never expires this way.
    pub fn lobby_expired(&self, now: Timestamp) -> bool {
        let idle_limit = u64::try_from(LOBBY_IDLE_LIMIT.as_millis()).unwrap_or(u64::MAX);
        self.awaits_start()
            && self
                .timing
                .lobby_changed_at
                .is_some_and(|at| now.millis_since(at) > idle_limit)
    }
}
