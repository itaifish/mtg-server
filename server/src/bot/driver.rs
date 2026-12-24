use std::collections::{HashMap, HashSet};
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mtg_engine::game::state::{GameState, GameStatus};
use uuid::Uuid;

use super::availability::BotOpponent;
use super::commit::{commit, Outcome};
#[cfg(test)]
use super::follow_trail::FollowTrail;
use super::seat::{bot_player, waits_on, BotSeat, Caught, Decision, LogNeed, LogRead};
use super::slots::{DecisionSlots, DECISION_SLOTS};
use crate::game_seed::GameSeed;
use crate::store::GameStore;

/// A seat nobody has used for this long is dropped, and the game stops
/// counting against `MAX_BOT_GAMES_PER_TASK`. A game whose tab was closed
/// then frees its room after 5 minutes. A person who thinks longer than that
/// costs one read of the whole log on the bot's next decision, which is the
/// work a restart of the server costs.
const SEAT_IDLE_LIMIT: Duration = Duration::from_secs(5 * 60);
/// A task renews its lease on the game before each decision. When a task
/// stops without releasing it, as when its server stops, no other task can
/// play the game for at most this long.
const DRIVER_LEASE: Duration = Duration::from_secs(30);
/// The most bot games a server plays at once, counting the games a task
/// plays now and the games whose seat is parked. A server runs one decision
/// at a time and queues the rest, and the bot's clock runs while a decision
/// waits in the queue. A wait longer than `DRIVER_LEASE` also lets a task on
/// another server take the game.
///
/// The limit also bounds the memory the bot uses. A task holds the game, and
/// the whole log when its seat is new, while it waits for its decision. A
/// parked seat holds the game as the bot environment followed it. So the
/// games a server plays and the games whose seat it parks add up to no more
/// than this, for games of any age.
pub const MAX_BOT_GAMES_PER_TASK: usize = 32;

/// A seat between two decisions, and when it was put down.
struct ParkedSeat {
    seat: BotSeat,
    parked_at: Instant,
}

/// What handlers saw of a game since its task last read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kick {
    /// No handler kicked the game.
    Quiet,
    /// A handler saw the game change.
    Changed,
    /// A handler saw the game finished. The task reads the game again
    /// instead of parking its seat, and the read ends the task.
    Finished,
}

/// What one pass of the task did.
enum Step {
    /// The bot acted, or the game changed under it, so the bot looks again.
    Again,
    /// The game waits on the person.
    Waiting,
    /// The game is over or gone.
    Done,
}

/// A game with a bot seat that is over or waits on the bot, as a handler
/// last saw it.
pub struct BotGame {
    game_id: String,
    finished: bool,
}

impl BotGame {
    /// `None` for a game between people, and for a game that waits on the
    /// person. Most actions of a person leave the game waiting on that
    /// person, and a task started then would claim and release the game's
    /// lease in the store for nothing.
    pub fn of(state: &GameState) -> Option<Self> {
        let bot = bot_player(state)?;
        let finished = state.status == GameStatus::Finished;
        (finished || waits_on(state, &bot.id)).then(|| Self {
            game_id: state.game_id.clone(),
            finished,
        })
    }
}

/// Plays the bot's seat in every game that has one. A handler calls `kick`
/// after it reads or changes such a game and `BotGame::of` gives a game, and
/// one task per game then plays the bot's decisions until the game waits on
/// the person. Each server runs these tasks, so a task plays only while the
/// server holds the game's lease in the store, and a kick on another server
/// does nothing until the lease is released or runs out. Nothing else here
/// outlives the process. Before each decision a seat reads the logged
/// actions it has not followed, so a seat catches up on actions that another
/// server saved. After a restart, the next request for a game starts its
/// task again, and a new seat reads the whole log.
pub struct BotDrivers {
    opponent: BotOpponent,
    seeds: GameSeed,
    /// Every task on this server claims leases under this name. When a
    /// claim reports a database error after its update landed, the next
    /// claim renews that lease instead of waiting for it to run out.
    driver: String,
    /// The games a task plays now.
    running: Mutex<HashMap<String, Kick>>,
    seats: Mutex<HashMap<String, ParkedSeat>>,
    slots: DecisionSlots,
}

impl BotDrivers {
    pub fn new(opponent: BotOpponent, seeds: GameSeed) -> Arc<Self> {
        Arc::new(Self {
            opponent,
            seeds,
            driver: Uuid::new_v4().to_string(),
            running: Mutex::new(HashMap::new()),
            seats: Mutex::new(HashMap::new()),
            slots: DecisionSlots::new(DECISION_SLOTS),
        })
    }

    pub fn opponent(&self) -> &BotOpponent {
        &self.opponent
    }

    fn running(&self) -> MutexGuard<'_, HashMap<String, Kick>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn seats(&self) -> MutexGuard<'_, HashMap<String, ParkedSeat>> {
        self.seats.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Drops the seats of games that nobody has played for `SEAT_IDLE_LIMIT`.
    fn drop_idle_seats(seats: &mut HashMap<String, ParkedSeat>, now: Instant) {
        seats.retain(|_, parked| now.duration_since(parked.parked_at) < SEAT_IDLE_LIMIT);
    }

    /// Whether this server can play one more bot game without passing
    /// `MAX_BOT_GAMES_PER_TASK`. A game counts once, whether a task plays it
    /// or its seat is parked here. A server cannot see the seats that other
    /// servers parked, so a game whose seat is parked on two servers counts
    /// on both until `SEAT_IDLE_LIMIT`.
    pub fn has_room_for_a_game(&self) -> bool {
        let running = self.running();
        let mut seats = self.seats();
        Self::has_room(&running, &mut seats, None)
    }

    /// Whether `MAX_BOT_GAMES_PER_TASK` leaves room for one more game, or
    /// for `game_id` when it is given. A game that a task plays or whose
    /// seat is parked here takes its place already, so it always has room.
    /// Drops idle seats first. Lock `running` before `seats`.
    fn has_room(
        running: &HashMap<String, Kick>,
        seats: &mut HashMap<String, ParkedSeat>,
        game_id: Option<&str>,
    ) -> bool {
        Self::drop_idle_seats(seats, Instant::now());
        if game_id
            .is_some_and(|game_id| running.contains_key(game_id) || seats.contains_key(game_id))
        {
            return true;
        }
        let games: HashSet<&String> = running.keys().chain(seats.keys()).collect();
        games.len() < MAX_BOT_GAMES_PER_TASK
    }

    /// Keeps the seat for the game's next decision, and drops idle seats.
    /// With `MAX_BOT_GAMES_PER_TASK` other games played or parked here, the
    /// seat is dropped, and the game's next task reads the whole log. The
    /// seat of a game that a handler saw finished is dropped too.
    pub(super) fn park(&self, game_id: &str, seat: Option<BotSeat>) {
        let running = self.running();
        self.park_while_running_is_locked(&running, game_id, seat);
    }

    fn park_while_running_is_locked(
        &self,
        running: &HashMap<String, Kick>,
        game_id: &str,
        seat: Option<BotSeat>,
    ) {
        let Some(seat) = seat else {
            return;
        };
        if running.get(game_id) == Some(&Kick::Finished) {
            return;
        }
        let mut seats = self.seats();
        if !Self::has_room(running, &mut seats, Some(game_id)) {
            return;
        }
        seats.insert(
            game_id.to_string(),
            ParkedSeat {
                seat,
                parked_at: Instant::now(),
            },
        );
    }

    /// Call after a request read `game` or saved a change to it. The bot
    /// plays its decisions, and the seat of a finished game is dropped.
    /// Returns at once. A read starts the bot when no task plays the game,
    /// as after a restart of the server. With `MAX_BOT_GAMES_PER_TASK`
    /// tasks playing other games, no task starts. A client reads its game
    /// every few seconds, and that read kicks the game again.
    pub fn kick(self: &Arc<Self>, store: &Arc<GameStore>, game: BotGame) {
        let BotGame { game_id, finished } = game;
        if finished {
            self.drop_finished(&game_id);
            return;
        }
        if self.claim(&game_id) {
            tokio::spawn(Arc::clone(self).drive(Arc::clone(store), game_id));
        }
    }

    /// Drops the seat of a finished game. A task that plays the game can
    /// be about to park the seat, so the game is marked for that task too.
    pub(super) fn drop_finished(&self, game_id: &str) {
        let mut running = self.running();
        if let Some(kick) = running.get_mut(game_id) {
            *kick = Kick::Finished;
        }
        self.seats().remove(game_id);
    }

    /// Whether the caller starts a task for the game. A game that a task
    /// plays is marked as kicked instead.
    pub(super) fn claim(&self, game_id: &str) -> bool {
        let mut running = self.running();
        if let Some(kick) = running.get_mut(game_id) {
            if *kick == Kick::Quiet {
                *kick = Kick::Changed;
            }
            return false;
        }
        if !Self::has_room(&running, &mut self.seats(), Some(game_id)) {
            return false;
        }
        running.insert(game_id.to_string(), Kick::Quiet);
        true
    }

    /// The claim of the task that plays the game.
    pub(super) fn claimed<'a>(&'a self, game_id: &'a str) -> Claimed<'a> {
        Claimed {
            drivers: self,
            game_id,
        }
    }

    fn unpark(&self, game_id: &str) -> Option<BotSeat> {
        self.seats().remove(game_id).map(|parked| parked.seat)
    }

    async fn drive(self: Arc<Self>, store: Arc<GameStore>, game_id: String) {
        let driver = self.driver.as_str();
        let mut claimed = self.claimed(&game_id);
        let mut seat = self.unpark(&game_id);
        loop {
            match store.claim_bot_driver(&game_id, driver, DRIVER_LEASE).await {
                Ok(true) => {}
                // Another server plays the game now, and a later request
                // for the game can reach this server again. A new seat would
                // read and replay the whole log on the bot's clock. The seat
                // kept here reads only the actions saved since.
                Ok(false) => {
                    self.park(&game_id, seat);
                    return;
                }
                Err(error) => {
                    tracing::error!(game_id, %error, "the bot could not claim the game");
                    self.park(&game_id, seat);
                    return;
                }
            }
            let step = self.step(&store, &game_id, &mut seat).await;
            if matches!(step, Ok(Step::Again)) {
                continue;
            }
            if let Err(error) = store.release_bot_driver(&game_id, driver).await {
                tracing::warn!(game_id, %error, "the bot could not release the game");
            }
            match step {
                Ok(Step::Again) => {}
                Ok(Step::Waiting) => {
                    claimed = match claimed.finish_unless_kicked(&mut seat) {
                        Some(claimed) => claimed,
                        None => return,
                    };
                }
                Ok(Step::Done) => return,
                Err(error) => {
                    tracing::error!(game_id, %error, "the bot stopped playing the game");
                    self.park(&game_id, seat);
                    return;
                }
            }
        }
    }

    /// Reads the game, and when the game waits on the bot, the logged
    /// actions the seat has not followed. Has the seat follow them and
    /// decide off the async runtime, and saves the actions of the decision.
    /// `seat` is `None` until the task's first decision, and a new seat
    /// reads the whole log.
    async fn step(
        &self,
        store: &GameStore,
        game_id: &str,
        seat: &mut Option<BotSeat>,
    ) -> Result<Step, anyhow::Error> {
        let Some(game) = store.get(game_id).await? else {
            return Ok(Step::Done);
        };
        let state = game.state;
        let Some(bot_id) = bot_player(&state).map(|bot| bot.id.clone()) else {
            return Ok(Step::Done);
        };
        if state.status == GameStatus::Finished {
            return Ok(Step::Done);
        }
        // The task reads the game again after each action of the bot, and
        // the last of them leaves the game waiting on the person. A task on
        // another server can also play the bot's decision before this task
        // reads the game. The seat reads the log only for a decision, so
        // neither case reads the log, and a new seat reads no whole log.
        if !waits_on(&state, &bot_id) {
            return Ok(Step::Waiting);
        }
        let mut current = seat
            .take()
            .unwrap_or_else(|| BotSeat::new(bot_id.as_str(), self.seeds.next_seed()));
        let read = match current.log_need(&state) {
            LogNeed::Nothing => LogRead::Nothing,
            LogNeed::FromStart => LogRead::FromStart(store.game_log(game_id).await?.map(Box::new)),
            LogNeed::After(followed) => {
                LogRead::After(store.logged_actions_after(game_id, followed).await?)
            }
        };
        let policy = self.opponent.policy();
        let expected = state.action_count;
        let decided = self
            .slots
            .run(move || {
                let caught = current.follow(read, &state);
                let decision = match caught {
                    Caught::Up => current.decide(&state, policy.as_deref()),
                    Caught::StoredGameBehind => None,
                };
                (current, caught, decision)
            })
            .await;
        let (current, caught, decision) = match decided {
            Ok(decided) => decided,
            Err(error) if error.is_panic() => {
                // The seat is lost with the panic. A new seat would follow
                // the same log to the same decision and panic again.
                tracing::error!(
                    game_id,
                    %error,
                    "the bot's decision panicked, so the bot concedes the game"
                );
                let concession = Decision::concession();
                return match commit(store, game_id, &bot_id, expected, &concession).await? {
                    Outcome::Accepted | Outcome::Stale => Ok(Step::Again),
                    Outcome::Refused => Ok(Step::Done),
                };
            }
            Err(error) => return Err(error.into()),
        };
        let current = seat.insert(current);
        if caught == Caught::StoredGameBehind {
            return Ok(Step::Again);
        }
        let Some(decision) = decision else {
            return Ok(Step::Waiting);
        };
        match commit(store, game_id, current.bot_id(), expected, &decision).await? {
            Outcome::Accepted => {
                current.accepted();
                Ok(Step::Again)
            }
            Outcome::Stale => Ok(Step::Again),
            Outcome::Refused if current.refused() => Ok(Step::Again),
            Outcome::Refused => {
                tracing::error!(
                    game_id,
                    "the engine refused every action of the bot, a concession included"
                );
                Ok(Step::Done)
            }
        }
    }

    #[cfg(test)]
    pub fn plays(&self, game_id: &str) -> bool {
        self.running().contains_key(game_id)
    }

    #[cfg(test)]
    pub fn driver(&self) -> &str {
        &self.driver
    }

    /// The slots the decisions of this server run in, so a test can take
    /// one as the decision of another game does.
    #[cfg(test)]
    pub fn decision_slots(&self) -> DecisionSlots {
        self.slots.clone()
    }

    #[cfg(test)]
    pub fn parked_seats(&self) -> usize {
        self.seats().len()
    }

    /// What the seat parked for the game followed, when it follows the game.
    #[cfg(test)]
    pub fn parked_trail(&self, game_id: &str) -> Option<FollowTrail> {
        self.seats()
            .get(game_id)
            .and_then(|parked| parked.seat.trail().cloned())
    }

    /// Waits until no task plays the game.
    #[cfg(test)]
    pub async fn settled(&self, game_id: &str) {
        while self.plays(game_id) {
            tokio::task::yield_now().await;
        }
    }
}

/// A task's claim on its game in `running`. The drop removes the game, so a
/// task that panics leaves the game free for the next kick.
pub(super) struct Claimed<'a> {
    drivers: &'a BotDrivers,
    game_id: &'a str,
}

impl<'a> Claimed<'a> {
    /// Ends the task unless a handler kicked the game since the task last
    /// read it, and returns the claim of a task that goes on. The seat is
    /// parked in the same step, so a task that a later kick starts finds it.
    pub(super) fn finish_unless_kicked(self, seat: &mut Option<BotSeat>) -> Option<Self> {
        let drivers = self.drivers;
        let mut running = drivers.running();
        match running.get_mut(self.game_id) {
            Some(kick @ Kick::Changed) => {
                *kick = Kick::Quiet;
                return Some(self);
            }
            Some(Kick::Finished) => return Some(self),
            Some(Kick::Quiet) | None => {}
        }
        // The game still counts as played while its seat is parked, so the
        // seat finds room even when the server is full.
        drivers.park_while_running_is_locked(&running, self.game_id, seat.take());
        running.remove(self.game_id);
        drop(running);
        // A kick can start the game's next task from here on, and a drop of
        // this claim would remove the game while that task plays it.
        mem::forget(self);
        None
    }
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        self.drivers.running().remove(self.game_id);
    }
}
