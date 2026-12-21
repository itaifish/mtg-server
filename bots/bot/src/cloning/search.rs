//! The path through the environment's decision tree that applies what the
//! purposeful bot did. The search steps copies of the environment and
//! compares the actions each copy applies with the bot's (see
//! `signature`). It tries first the candidates that point at objects the
//! bot's actions name, so most paths need one try per sub-point.

use std::collections::{BTreeSet, HashMap};

use mtg_bots_contract::view::{Candidate, CandidateIndex, Ref};
use mtg_bots_contract::vocab::{CandKind, Seat};
use mtg_engine::action::LoggedAction;
use mtg_engine::game::card::ObjectId;
use mtg_env::Env;
use thiserror::Error;

use crate::cloning::signature::{mentioned_numbers, signatures, Signature};

/// The most environment steps one search may take. A cast with targets
/// and several mana sub-points takes about ten on the first try.
pub const DEFAULT_MAX_STEPS: usize = 512;

/// A candidate of the same kind as the bot's action sorts ahead of one that
/// points at every named object.
const KIND_WEIGHT: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Unmappable {
    #[error("the bot took no action")]
    NoAction,
    #[error("the bot acted for another player")]
    OtherPlayer,
    #[error("no path through the decision tree applies the bot's actions within {0} steps")]
    NoPath(usize),
}

/// The candidate kind that starts each kind of action at a priority point.
fn root_kind(signature: &Signature) -> Option<CandKind> {
    match signature {
        Signature::Pass => Some(CandKind::PassPriority),
        Signature::PlayLand(_) => Some(CandKind::PlayLand),
        Signature::Cast { .. } => Some(CandKind::CastSpell),
        Signature::Activate { .. } => Some(CandKind::ActivateAbility),
        Signature::Combat(_) | Signature::Answer(_) | Signature::Other(_) => None,
    }
}

struct Search {
    seat: Seat,
    player: String,
    base: usize,
    target: Vec<Signature>,
    mentioned: BTreeSet<u64>,
    kind: Option<CandKind>,
    objects: HashMap<u32, ObjectId>,
    steps_left: usize,
    max_steps: usize,
}

enum Prefix {
    Complete,
    Partial,
    Differs,
}

impl Search {
    fn produced(&self, env: &Env) -> Vec<Signature> {
        let mine: Vec<LoggedAction> = env.action_log()[self.base..]
            .iter()
            .filter(|entry| entry.player_id == self.player)
            .cloned()
            .collect();
        signatures(&mine)
    }

    fn agrees(&self, produced: &[Signature]) -> bool {
        produced
            .iter()
            .zip(&self.target)
            .all(|(actual, expected)| expected.matches(actual))
    }

    fn prefix(&self, env: &Env) -> Prefix {
        let produced = self.produced(env);
        match (self.agrees(&produced), produced.len() >= self.target.len()) {
            (false, _) => Prefix::Differs,
            (true, true) => Prefix::Complete,
            (true, false) => Prefix::Partial,
        }
    }

    fn score(&self, candidate: &Candidate) -> usize {
        let named = candidate
            .refs
            .iter()
            .filter(|reference| match reference {
                Some(Ref::Object(handle)) => self
                    .objects
                    .get(&handle.0)
                    .is_some_and(|object| self.mentioned.contains(object)),
                _ => false,
            })
            .count();
        let kind = usize::from(self.kind == Some(candidate.kind)) * KIND_WEIGHT;
        kind + named
    }

    fn order(&self, env: &Env) -> Vec<u16> {
        let candidates = &env.legal(self.seat).candidates;
        let mut order: Vec<(usize, u16)> = candidates
            .iter()
            .enumerate()
            .map(|(index, candidate)| {
                (
                    self.score(candidate),
                    u16::try_from(index).unwrap_or(u16::MAX),
                )
            })
            .collect();
        order.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
        order.into_iter().map(|(_, index)| index).collect()
    }

    fn visit(&self, env: &Env) -> Visit {
        match self.prefix(env) {
            Prefix::Complete => Visit::Found,
            Prefix::Differs => Visit::Dead,
            Prefix::Partial if env.outcome().is_some() || env.to_act() != Some(self.seat) => {
                Visit::Dead
            }
            Prefix::Partial => Visit::Open(self.order(env)),
        }
    }

    /// Whether `choice` completes the action with actions that already
    /// differ from the bot's. Stepping it would end in `Prefix::Differs` or
    /// in a refused action, so the search skips the step and still counts
    /// it, and the search takes the same path as when it steps.
    fn completes_otherwise(&self, env: &Env, choice: CandidateIndex) -> bool {
        let Some(actions) = env.completing_actions(self.seat, choice) else {
            return false;
        };
        let mut produced = self.produced(env);
        produced.extend(actions.iter().filter_map(Signature::of));
        !self.agrees(&produced)
    }

    /// Depth-first over the decision tree from `root`, children in `order`.
    /// The open branch lives in heap vectors, so a path of `max_steps`
    /// sub-points needs no more thread stack than a path of one. A recursive
    /// walk would keep an `Env` clone on the stack per sub-point, and a storm
    /// turn with dozens of mana and target sub-points needs more than the
    /// 2 MiB stack Rust gives a spawned thread.
    fn search(&mut self, root: &Env) -> Result<Option<Path>, Unmappable> {
        let order = match self.visit(root) {
            Visit::Found => return Ok(Some(Path::default())),
            Visit::Dead => return Ok(None),
            Visit::Open(order) => order,
        };
        let mut frames = vec![Frame { order, next: 0 }];
        let mut path = Path::default();
        while let Some(frame) = frames.last_mut() {
            let Some(index) = frame.order.get(frame.next).copied() else {
                frames.pop();
                path.steps.pop();
                continue;
            };
            frame.next += 1;
            if self.steps_left == 0 {
                return Err(Unmappable::NoPath(self.max_steps));
            }
            self.steps_left -= 1;
            let parent = path.steps.last().map_or(root, |(_, env)| env);
            if self.completes_otherwise(parent, CandidateIndex(index)) {
                continue;
            }
            let mut next = parent.clone();
            if next.step(self.seat, CandidateIndex(index)).is_err() {
                continue;
            }
            match self.visit(&next) {
                Visit::Dead => {}
                Visit::Found => {
                    path.steps.push((CandidateIndex(index), next));
                    return Ok(Some(path));
                }
                Visit::Open(order) => {
                    path.steps.push((CandidateIndex(index), next));
                    frames.push(Frame { order, next: 0 });
                }
            }
        }
        Ok(None)
    }
}

/// What the search does with one game: stop there, give it up, or try its
/// candidates in this order.
enum Visit {
    Found,
    Dead,
    Open(Vec<u16>),
}

/// One open decision of the branch the search is on, and the next of its
/// candidates to try.
struct Frame {
    order: Vec<u16>,
    next: usize,
}

fn handles(env: &Env, seat: Seat) -> HashMap<u32, ObjectId> {
    env.state()
        .objects
        .keys()
        .filter_map(|object| {
            env.handle_of(seat, *object)
                .map(|handle| (handle.0, *object))
        })
        .collect()
}

/// A path through the decision tree: each candidate, in the environment's
/// order, with the game after it is taken. The search already stepped
/// these games, so a caller takes the last one instead of stepping again.
#[derive(Debug, Clone, Default)]
pub struct Path {
    pub steps: Vec<(CandidateIndex, Env)>,
}

impl Path {
    pub fn choices(&self) -> Vec<CandidateIndex> {
        self.steps.iter().map(|(choice, _)| *choice).collect()
    }
}

/// The path that takes `seat` from its current decision to a game where it
/// has applied `target`, the bot's actions from one step. `seat` must be at
/// the start of an action.
pub fn path_for(
    env: &Env,
    seat: Seat,
    target: &[LoggedAction],
    max_steps: usize,
) -> Result<Path, Unmappable> {
    let player = env.player_id(seat).to_owned();
    if target.iter().any(|entry| entry.player_id != player) {
        return Err(Unmappable::OtherPlayer);
    }
    let wanted = signatures(target);
    let Some(first) = wanted.first() else {
        return Err(Unmappable::NoAction);
    };
    let mut search = Search {
        seat,
        player,
        base: env.action_log().len(),
        kind: root_kind(first),
        target: wanted,
        mentioned: mentioned_numbers(target),
        objects: handles(env, seat),
        steps_left: max_steps,
        max_steps,
    };
    match search.search(env)? {
        Some(path) if !path.steps.is_empty() => Ok(path),
        _ => Err(Unmappable::NoPath(max_steps)),
    }
}
