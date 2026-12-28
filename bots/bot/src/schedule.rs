//! Which game an actor plays next. Every draw hashes the run id, the actor
//! id and the game's number, so an actor's schedule repeats exactly from
//! its ids and the checkpoints it saw.

use mtg_bots_contract::episode::CheckpointId;
use mtg_bots_contract::vocab::{Mode, Seat, Vocabulary};
use mtg_engine::soak::{Deck, Matchup};
use mtg_env::POLICY_STREAM;
use thiserror::Error;

use crate::catalog::Checkpoints;
use crate::game::{GameSpec, ScenarioStart, SeatPlan};
use crate::players::{BotKind, Player};
use crate::scenario::draw::ScenarioDraw;
use crate::seeds::{domain, episode_id, index, uniform, word};

/// The share of self-play games against a past checkpoint (Steps 4 and 5).
pub const PAST_SHARE: f64 = 0.2;
/// The salt that separates the pick of a past checkpoint from the draw of
/// whether to play one.
const PAST_PICK: &[u8] = b"past-pick";

#[derive(Debug, Clone, PartialEq)]
pub enum ActorMode {
    /// The purposeful bot in both seats, both recorded (Step 3).
    BehaviorCloning,
    /// The latest checkpoint against itself, both seats recorded, or with
    /// probability `past_share` against a past checkpoint, the latest seat
    /// recorded (Steps 4 and 5). In a scenario game the past checkpoint
    /// never takes the Storm seat.
    SelfPlay { past_share: f64 },
    /// The latest checkpoint of the probe run plays `deck` against the
    /// frozen `opponent`, and only its seat is recorded (Step 6a).
    Probe { deck: Deck, opponent: Player },
}

impl ActorMode {
    pub fn mode(&self) -> Mode {
        match self {
            Self::BehaviorCloning => Mode::BehaviorCloning,
            Self::SelfPlay { .. } => Mode::SelfPlay,
            Self::Probe { .. } => Mode::Probe,
        }
    }

    pub fn needs_checkpoint(&self) -> bool {
        !matches!(self, Self::BehaviorCloning)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ScheduleError {
    #[error("the learner has published no checkpoint yet")]
    NoCheckpoint,
    #[error("no seat-cell of the actor holds the probe deck {0}")]
    NoProbeCell(&'static str),
    #[error("the actor has no seat-cells to play")]
    NoCells,
}

#[derive(Debug, Clone)]
pub struct Schedule {
    pub run_id: String,
    pub actor_id: String,
    pub cells: Vec<Matchup>,
    pub mode: ActorMode,
    pub scenarios: ScenarioDraw,
}

fn plan(player: Player, record: bool) -> SeatPlan {
    SeatPlan { player, record }
}

/// The seats of a scenario game. Only the rows of a recorded seat train,
/// and the scripted steps set up the Storm seat. A past checkpoint is not
/// recorded, so it takes the other seat.
fn scenario_seats(mut seats: [SeatPlan; 2], storm_seat: Seat) -> [SeatPlan; 2] {
    if !seats[storm_seat.index()].record {
        seats.swap(storm_seat.index(), storm_seat.opponent().index());
    }
    seats
}

impl Schedule {
    /// The game numbered `game`. `unix_ms` stamps the episode id.
    pub fn game(
        &self,
        game: u64,
        checkpoints: &Checkpoints,
        unix_ms: u64,
    ) -> Result<GameSpec, ScheduleError> {
        let number = game.to_le_bytes();
        let parts: [&[u8]; 3] = [self.run_id.as_bytes(), self.actor_id.as_bytes(), &number];
        let latest = match (&checkpoints.latest, self.mode.needs_checkpoint()) {
            (Some(latest), _) => Some(latest.clone()),
            (None, true) => return Err(ScheduleError::NoCheckpoint),
            (None, false) => None,
        };
        let (matchup, seats) = match &self.mode {
            ActorMode::BehaviorCloning => {
                let bot = || plan(Player::Bot(BotKind::Purposeful), true);
                (self.cell(&parts)?, [bot(), bot()])
            }
            ActorMode::SelfPlay { past_share } => {
                let latest = latest.ok_or(ScheduleError::NoCheckpoint)?;
                let cell = self.cell(&parts)?;
                (
                    cell,
                    self.self_play(&parts, latest, &checkpoints.past, *past_share),
                )
            }
            ActorMode::Probe { deck, opponent } => {
                let latest = latest.ok_or(ScheduleError::NoCheckpoint)?;
                let options: Vec<(Matchup, Seat)> = self
                    .cells
                    .iter()
                    .flat_map(|cell| {
                        let play = (cell.first == *deck).then_some((*cell, Seat::Play));
                        let draw = (cell.second == *deck).then_some((*cell, Seat::Draw));
                        play.into_iter().chain(draw)
                    })
                    .collect();
                if options.is_empty() {
                    return Err(ScheduleError::NoProbeCell(deck.preset_id()));
                }
                let (cell, probe_seat) = options[index(domain::SEAT_CELL, &parts, options.len())];
                let mut seats = [plan(opponent.clone(), false), plan(opponent.clone(), false)];
                seats[probe_seat.index()] = plan(Player::Checkpoint(latest), true);
                (cell, seats)
            }
        };
        let game_seed = word(domain::GAME_SEED, &parts);
        let scripted = match &self.mode {
            ActorMode::SelfPlay { .. } => self.scenarios.pick(&parts),
            ActorMode::BehaviorCloning | ActorMode::Probe { .. } => None,
        };
        let episode_id = episode_id(unix_ms, &parts);
        Ok(match scripted {
            Some((scenario, takeover)) => GameSpec {
                matchup: scenario.matchup,
                game_seed: scenario.fixed_seed().unwrap_or(game_seed),
                episode_id,
                seats: scenario_seats(seats, scenario.storm_seat),
                scenario: Some(ScenarioStart {
                    scenario,
                    takeover,
                    policy_seed: game_seed ^ POLICY_STREAM,
                }),
            },
            None => GameSpec {
                matchup,
                game_seed,
                episode_id,
                seats,
                scenario: None,
            },
        })
    }

    fn cell(&self, parts: &[&[u8]]) -> Result<Matchup, ScheduleError> {
        if self.cells.is_empty() {
            return Err(ScheduleError::NoCells);
        }
        Ok(self.cells[index(domain::SEAT_CELL, parts, self.cells.len())])
    }

    fn self_play(
        &self,
        parts: &[&[u8]],
        latest: CheckpointId,
        past: &[CheckpointId],
        past_share: f64,
    ) -> [SeatPlan; 2] {
        let pool: Vec<&CheckpointId> = past.iter().filter(|id| **id != latest).collect();
        if pool.is_empty() || uniform(domain::OPPONENT, parts) >= past_share {
            let latest = Player::Checkpoint(latest);
            return [plan(latest.clone(), true), plan(latest, true)];
        }
        let picked: Vec<&[u8]> = parts.iter().copied().chain([PAST_PICK]).collect();
        let opponent = pool[index(domain::OPPONENT, &picked, pool.len())].clone();
        let latest_seat = Seat::ALL[index(domain::SEAT_CELL, &picked, Seat::ALL.len())];
        let mut seats = [
            plan(Player::Checkpoint(opponent.clone()), false),
            plan(Player::Checkpoint(opponent), false),
        ];
        seats[latest_seat.index()] = plan(Player::Checkpoint(latest), true);
        seats
    }
}
