//! One game between two seats, played one decision at a time.

use std::cell::RefCell;
use std::mem::swap;
use std::sync::Arc;

use mtg_bots_contract::encode::{canonicalize, encode_candidates};
use mtg_bots_contract::error::ContractError;
use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::lists::DeckList;
use mtg_bots_contract::view::{Candidate, CandidateIndex, DecisionPoint, Handle, PublicView};
use mtg_bots_contract::vocab::{DecisionKind, Seat, Vocabulary};
use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::engine::actions::pregame::choose_first_player;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::continuous::while_frozen;
use mtg_engine::game::state::{GameState, GameStatus};
use mtg_engine::soak::{new_lobby_with_lists, pregame_step, ListLobbyError, SeatList};
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

use crate::config::{EnvConfig, MULLIGAN_STREAM, POLICY_STREAM};
use crate::fault::{EnvFault, FaultContext};
use crate::forced::{automatic, Automatic};
use crate::handles::SeatHandles;
use crate::lists::{starting_copies, SeatCopies};
use crate::seats::Seats;
use crate::tree::{
    legal_actions, listed, root, Build, Child, Ctx, Expansion, Memo, Next, Opening, Planned,
};
use crate::view::{public_view, visible, ViewInputs};

/// How often `perturb_hidden` swaps a hand card into the library.
const SWAP_CHANCE: f64 = 0.5;

/// How a game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    /// `None` for a draw.
    pub winner: Option<Seat>,
    /// The game reached the turn cap, which is a draw.
    pub turn_cap: bool,
    pub turns: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepOutcome {
    /// The seat decides next.
    Decide(Seat),
    Finished(Outcome),
}

/// The decisions of a game so far, by who made them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DecisionCounts {
    /// Indexed by `Seat::index`.
    pub policy: [u32; 2],
    pub forced: u32,
    pub macro_paid: u32,
    /// The oracle's search nodes over all decision points, and the most at
    /// one point.
    pub oracle_nodes: u64,
    pub most_oracle_nodes: u32,
    /// The casts the oracle previewed on a copy of the game.
    pub previews: u64,
}

/// The decision point the policy sees now.
#[derive(Debug, Clone)]
struct Shown {
    seat: Seat,
    build: Build,
    point: DecisionPoint,
    /// In the order of `point.candidates`.
    children: Vec<Child>,
}

/// A decision point as `Env::next_point` found it.
struct Listing {
    seat: Seat,
    build: Build,
    expansion: Expansion,
    /// The oracle's search nodes for the point.
    nodes: u32,
    next: ListedNext,
}

enum ListedNext {
    /// The environment takes this child itself, as a forced or macro
    /// decision.
    Automatic(usize, Automatic),
    /// The seat decides, and sees this.
    Shown(PublicView),
}

#[derive(Debug, Clone)]
pub struct Env {
    state: GameState,
    /// Copies of the environment share the starting game until one of them
    /// changes it.
    start: Arc<GameState>,
    seats: Seats,
    config: EnvConfig,
    game_seed: u64,
    policy_seed: u64,
    /// Indexed by `Seat::index`.
    handles: [SeatHandles; 2],
    /// Each seat's list as the copies the lobby loaded, indexed by
    /// `Seat::index`.
    copies: [SeatCopies; 2],
    log: Vec<LoggedAction>,
    /// The action being built, when it is past its first sub-point.
    building: Option<(Seat, Build)>,
    shown: Option<Shown>,
    /// The picks of the action being built, in order.
    prefix: Vec<Candidate>,
    game_step: u32,
    counts: DecisionCounts,
    outcome: Option<Outcome>,
    empty: DecisionPoint,
    memo: RefCell<Memo>,
}

fn setup_fault(reason: impl Into<String>) -> EnvFault {
    EnvFault::DeadEnd {
        context: FaultContext {
            seat: Seat::Play,
            card: None,
            decision: DecisionKind::Mulligan,
        },
        reason: reason.into(),
    }
}

/// The seat of the lobby's player `index`, the first list on the play.
const LOBBY_SEATS: [Seat; 2] = [Seat::Play, Seat::Draw];

fn list_fault(error: &ListLobbyError) -> EnvFault {
    EnvFault::IllegalList {
        seat: LOBBY_SEATS[error.position()],
        reason: error.to_string(),
    }
}

impl Env {
    /// A game of `lists` with the first list on the play. Both lists are
    /// checked as Modern decks a bot can read before the game starts. The
    /// game RNG draws from `seed` and the policy from `seed ^ POLICY_STREAM`.
    /// Both seats take mulligans with the soak bot's heuristic.
    pub fn new(lists: &[SeatList; 2], seed: u64, config: &EnvConfig) -> Result<Self, EnvFault> {
        let [first_list, second_list] = lists;
        let mut state = new_lobby_with_lists([first_list, second_list], seed)
            .map_err(|error| list_fault(&error))?
            .state;
        let tables = Tables::embedded();
        let mut lobby_copies = Vec::with_capacity(LOBBY_SEATS.len());
        for (seat, player) in LOBBY_SEATS.iter().zip(&state.players) {
            let copies = starting_copies(&state, &player.id, tables).map_err(|reason| {
                EnvFault::IllegalList {
                    seat: *seat,
                    reason,
                }
            })?;
            lobby_copies.push(copies);
        }
        let copies: [SeatCopies; 2] = lobby_copies
            .try_into()
            .map_err(|_| setup_fault("the lobby does not have two players"))?;
        let mut mulligans = ChaCha8Rng::seed_from_u64(seed ^ MULLIGAN_STREAM);
        let first = state
            .players
            .first()
            .map(|player| player.id.clone())
            .ok_or_else(|| setup_fault("the lobby has no players"))?;
        loop {
            if state.status == GameStatus::ChoosingPlayOrder {
                let chooser = state
                    .play_order_chooser
                    .clone()
                    .ok_or_else(|| setup_fault("nobody chooses the play order"))?;
                choose_first_player(&mut state, &chooser, &first)
                    .map_err(|error| setup_fault(error.to_string()))?;
                continue;
            }
            match pregame_step(&mut mulligans, &mut state) {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(failure) => return Err(setup_fault(failure.to_string())),
            }
        }
        let seats = Seats::new(&state).ok_or_else(|| setup_fault("the game has no turn order"))?;
        let mut env = Self {
            start: Arc::new(state.clone()),
            state,
            seats,
            config: config.clone(),
            game_seed: seed,
            policy_seed: seed ^ POLICY_STREAM,
            handles: [SeatHandles::default(), SeatHandles::default()],
            copies,
            log: vec![],
            building: None,
            shown: None,
            prefix: vec![],
            game_step: 0,
            counts: DecisionCounts::default(),
            outcome: None,
            empty: DecisionPoint {
                kind: DecisionKind::PriorityAction,
                candidates: vec![],
            },
            memo: RefCell::new(Memo::default()),
        };
        env.sync();
        env.check_end();
        env.refresh()?;
        Ok(env)
    }

    pub fn to_act(&self) -> Option<Seat> {
        self.shown.as_ref().map(|shown| shown.seat)
    }

    /// What `seat` sees now. The acting seat also sees the earlier picks
    /// of the action it is building.
    pub fn observe(&self, seat: Seat) -> PublicView {
        let prefix: &[Candidate] = if self.to_act() == Some(seat) {
            &self.prefix
        } else {
            &[]
        };
        public_view(
            &self.state,
            &ViewInputs {
                seats: &self.seats,
                seat,
                handles: &self.handles[seat.index()],
                copies: &self.copies[seat.index()],
                tables: Tables::embedded(),
                turn_cap: self.config.turn_cap,
                prefix,
            },
        )
    }

    /// The decision `seat` faces now, with its exact legal candidates in
    /// canonical order. A seat that does not act has an empty point.
    pub fn legal(&self, seat: Seat) -> &DecisionPoint {
        match &self.shown {
            Some(shown) if shown.seat == seat => &shown.point,
            _ => &self.empty,
        }
    }

    /// Takes candidate `choice` of `seat`'s decision point, then every
    /// forced and macro decision after it.
    pub fn step(&mut self, seat: Seat, choice: CandidateIndex) -> Result<StepOutcome, EnvFault> {
        if self.to_act() != Some(seat) {
            return Err(self.fault_dead(seat, "the seat has no decision to make"));
        }
        let shown = self
            .shown
            .take()
            .ok_or_else(|| self.fault_dead(seat, "the seat has no decision to make"))?;
        let Some(child) = shown.children.get(usize::from(choice.0)).cloned() else {
            let reason = format!("candidate {} is not listed", choice.0);
            self.shown = Some(shown);
            return Err(self.fault_dead(seat, reason));
        };
        self.counts.policy[seat.index()] += 1;
        self.game_step += 1;
        self.advance(seat, shown.build, child)?;
        self.refresh()?;
        Ok(match (self.outcome, self.to_act()) {
            (Some(outcome), _) => StepOutcome::Finished(outcome),
            (None, Some(seat)) => StepOutcome::Decide(seat),
            (None, None) => StepOutcome::Finished(Outcome {
                winner: None,
                turn_cap: false,
                turns: self.state.turn_number,
            }),
        })
    }

    /// The engine actions `seat` takes, in order, when candidate `choice`
    /// completes the action it is building. A paid action may be logged
    /// with a different payment, and every forced or macro decision after
    /// the action adds its actions to the log. `None` when the candidate
    /// leads to another sub-point, or is not listed.
    pub fn completing_actions(
        &self,
        seat: Seat,
        choice: CandidateIndex,
    ) -> Option<Vec<GameAction>> {
        let shown = self.shown.as_ref().filter(|shown| shown.seat == seat)?;
        match &shown.children.get(usize::from(choice.0))?.next {
            Next::Complete(planned) => Some(planned.iter().map(Planned::action).collect()),
            Next::Build(_) => None,
        }
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Every engine action taken since the game started, with the player who
    /// took it. Applied to `starting_state` through `mtg_engine::replay`,
    /// it rebuilds the game.
    pub fn action_log(&self) -> &[LoggedAction] {
        &self.log
    }

    /// The game once both seats kept their hands, before the first action.
    pub fn starting_state(&self) -> &GameState {
        &self.start
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The decisions of the game so far, both seats and forced decisions
    /// included. The next decision has this position.
    pub fn game_step(&self) -> u32 {
        self.game_step
    }

    pub fn game_seed(&self) -> u64 {
        self.game_seed
    }

    pub fn policy_seed(&self) -> u64 {
        self.policy_seed
    }

    pub fn counts(&self) -> DecisionCounts {
        self.counts
    }

    /// Whether the acting seat is part way through building an action.
    pub fn in_action(&self) -> bool {
        !self.prefix.is_empty()
    }

    /// The handle `seat` has for an engine object it can see.
    pub fn handle_of(&self, seat: Seat, object: ObjectId) -> Option<Handle> {
        self.handles[seat.index()].handle(object)
    }

    /// The seat's list as the lobby loaded it.
    pub fn list(&self, seat: Seat) -> &DeckList {
        self.copies[seat.index()].list()
    }

    /// The engine id of the player in `seat`.
    pub fn player_id(&self, seat: Seat) -> &str {
        self.seats.id(seat)
    }

    /// Changes what `seat` cannot see, for the leak test: swaps cards of the
    /// opponent's hand with cards of the opponent's library, shuffles both
    /// libraries and reseeds the game's random stream, then lists the
    /// current decision again. Returns false and changes nothing when a
    /// decision of `seat` shows it hidden cards, since those are then part
    /// of what it sees.
    pub fn perturb_hidden(&mut self, seat: Seat, seed: u64) -> Result<bool, EnvFault> {
        let shows_hidden = self
            .state
            .pending_decision
            .as_ref()
            .is_some_and(|decision| decision.player_id == self.seats.id(seat));
        if shows_hidden {
            return Ok(false);
        }
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let opponent = self.seats.id(seat.opponent()).to_string();
        if let Some(zones) = self.state.player_zones.get_mut(&opponent) {
            let mut hand: Vec<ObjectId> = zones.hand.iter().copied().collect();
            for card in hand.iter_mut() {
                if zones.library.is_empty() || !rng.gen_bool(SWAP_CHANCE) {
                    continue;
                }
                let position = rng.gen_range(0..zones.library.len());
                swap(card, &mut zones.library[position]);
            }
            zones.hand = hand.into_iter().collect();
        }
        for seat in Seat::ALL {
            if let Some(zones) = self.state.player_zones.get_mut(self.seats.id(*seat)) {
                zones.library.shuffle(&mut rng);
            }
        }
        self.state.rng = ChaCha8Rng::seed_from_u64(rng.gen());
        self.memo.borrow_mut().clear();
        self.sync();
        // The acting seat's point is listed again from the changed game, so
        // the test sees whether it moved. A seat that does not act has no
        // point to list.
        if self.to_act() == Some(seat) {
            if let Some(shown) = self.shown.take() {
                self.building = Some((shown.seat, shown.build));
            }
            self.refresh()?;
        }
        Ok(true)
    }

    fn fault_dead(&self, seat: Seat, reason: impl Into<String>) -> EnvFault {
        EnvFault::DeadEnd {
            context: FaultContext {
                seat,
                card: None,
                decision: DecisionKind::PriorityAction,
            },
            reason: reason.into(),
        }
    }

    fn sync(&mut self) {
        let tables = Tables::embedded();
        for seat in Seat::ALL {
            let seen = visible(&self.state, &self.seats, *seat, tables);
            self.handles[seat.index()].sync(&seen, *seat);
        }
    }

    fn check_end(&mut self) {
        if self.state.status == GameStatus::Finished {
            let winner = Seat::ALL.iter().copied().find(|seat| {
                self.state
                    .get_player(self.seats.id(*seat))
                    .is_some_and(|player| !player.has_lost)
            });
            let both_alive = Seat::ALL.iter().all(|seat| {
                self.state
                    .get_player(self.seats.id(*seat))
                    .is_some_and(|player| !player.has_lost)
            });
            self.outcome = Some(Outcome {
                winner: winner.filter(|_| !both_alive),
                turn_cap: false,
                turns: self.state.turn_number,
            });
        } else if self.state.turn_number > self.config.turn_cap {
            self.outcome = Some(Outcome {
                winner: None,
                turn_cap: true,
                turns: self.config.turn_cap,
            });
        }
    }

    fn apply(
        &mut self,
        seat: Seat,
        actions: Vec<Planned>,
        card: Option<String>,
    ) -> Result<(), EnvFault> {
        let player = self.seats.id(seat).to_string();
        let refusal = |message: String| EnvFault::Refusal {
            context: FaultContext {
                seat,
                card: card.clone(),
                decision: DecisionKind::PriorityAction,
            },
            message,
        };
        for planned in actions {
            let action = match planned {
                Planned::Engine(action) => {
                    action
                        .apply(&mut self.state, &player)
                        .map_err(|error| refusal(format!("{action:?}: {error}")))?;
                    action
                }
                Planned::Paid(paid) => {
                    let (paid, payment) = *paid;
                    let explicit = payment.explicit(&self.state, &player).ok_or_else(|| {
                        refusal(format!(
                            "the pool cannot pay {:?} for {paid:?}",
                            payment.cost
                        ))
                    })?;
                    let action = paid.with_payment(explicit);
                    match action.apply(&mut self.state, &player) {
                        Ok(()) => action,
                        Err(explicit_error) => {
                            // The engine refuses some explicit payments it
                            // could take from the pool itself, such as a
                            // Phyrexian symbol paid with life while
                            // Trinisphere raises the cost. A refused action
                            // leaves the game as it was (CR 732.1), so the
                            // same action is offered once more with the
                            // payment left to the engine.
                            let automatic = paid.with_payment_from_pool();
                            automatic.apply(&mut self.state, &player).map_err(|error| {
                                refusal(format!(
                                    "{action:?}: {explicit_error}; from the pool: {error}"
                                ))
                            })?;
                            automatic
                        }
                    }
                }
            };
            self.log.push(LoggedAction::new(player.as_str(), action));
            self.memo.borrow_mut().clear();
            self.sync();
        }
        self.check_end();
        Ok(())
    }

    fn card_of(&self, build: &Build) -> Option<String> {
        let object = match build {
            Build::Cast(cast) => Some(cast.object()),
            Build::Activate(activate) => Some(activate.object()),
            _ => None,
        }?;
        self.state
            .objects
            .get(&object)
            .map(|card| card.definition.name.clone())
    }

    fn advance(&mut self, seat: Seat, build: Build, child: Child) -> Result<(), EnvFault> {
        self.prefix.push(child.candidate);
        match child.next {
            Next::Build(next) => {
                self.building = Some((seat, *next));
                Ok(())
            }
            Next::Complete(actions) => {
                let card = self.card_of(&build);
                self.building = None;
                self.prefix.clear();
                self.apply(seat, actions, card)
            }
        }
    }

    /// Lists the next decision point, taking every forced and macro
    /// decision on the way.
    fn refresh(&mut self) -> Result<(), EnvFault> {
        loop {
            if self.outcome.is_some() {
                self.shown = None;
                return Ok(());
            }
            let building = self.building.take();
            let Listing {
                seat,
                build,
                expansion,
                nodes,
                next,
            } = while_frozen(&self.state, || self.next_point(building))?;
            self.counts.oracle_nodes += u64::from(nodes);
            self.counts.most_oracle_nodes = self.counts.most_oracle_nodes.max(nodes);
            self.counts.previews = self.memo.borrow().previews;
            let view = match next {
                ListedNext::Automatic(index, how) => {
                    let child = expansion.children[index].clone();
                    match how {
                        Automatic::Forced => self.counts.forced += 1,
                        Automatic::Macro => self.counts.macro_paid += 1,
                    }
                    self.game_step += 1;
                    self.advance(seat, build, child)?;
                    continue;
                }
                ListedNext::Shown(view) => view,
            };
            let (point, children) = canonical(seat, &view, expansion)?;
            self.shown = Some(Shown {
                seat,
                build,
                point,
                children,
            });
            return Ok(());
        }
    }

    /// The next decision point of the action being built, or of the next
    /// action, and what the environment does with it. The game does not
    /// change here, so `refresh` runs it with the continuous effects frozen.
    fn next_point(&self, building: Option<(Seat, Build)>) -> Result<Listing, EnvFault> {
        let Opening { seat, build, legal } = match building {
            Some((seat, build)) => Opening {
                seat,
                build,
                legal: legal_actions(&self.state, &self.seats, self.seats.id(seat), &self.memo),
            },
            None => root(&self.state, &self.seats, &self.memo)
                .ok_or_else(|| self.fault_dead(Seat::Play, "nobody can act"))?,
        };
        let ctx = Ctx::new(
            &self.state,
            &self.seats,
            seat,
            &self.handles[seat.index()],
            Tables::embedded(),
            (self.config.oracle_node_budget, &self.memo),
            legal,
        );
        let build = build.settled(&ctx)?;
        let expansion = listed(&ctx, &build)?;
        let nodes = ctx.budget.spent(self.config.oracle_node_budget);
        if expansion.children.is_empty() {
            return Err(self.fault_dead(
                seat,
                format!("no candidate is legal at a {:?} point", expansion.kind),
            ));
        }
        let next = match automatic(&ctx, &build, &expansion)? {
            Some((index, how)) => ListedNext::Automatic(index, how),
            None => ListedNext::Shown(self.observe_building(seat)),
        };
        Ok(Listing {
            seat,
            build,
            expansion,
            nodes,
            next,
        })
    }

    fn observe_building(&self, seat: Seat) -> PublicView {
        public_view(
            &self.state,
            &ViewInputs {
                seats: &self.seats,
                seat,
                handles: &self.handles[seat.index()],
                copies: &self.copies[seat.index()],
                tables: Tables::embedded(),
                turn_cap: self.config.turn_cap,
                prefix: &self.prefix,
            },
        )
    }
}

/// The point in canonical order, with two candidates that look the same
/// merged into the first: equal candidates, and candidates that encode the
/// same, as two that name identical objects the encoder folds into one
/// group token do.
fn canonical(
    seat: Seat,
    view: &PublicView,
    expansion: Expansion,
) -> Result<(DecisionPoint, Vec<Child>), EnvFault> {
    let fault = |error: ContractError| EnvFault::Encode {
        context: FaultContext {
            seat,
            card: None,
            decision: expansion.kind,
        },
        reason: error.to_string(),
        overflow: error.is_overflow(),
    };
    let mut children: Vec<Child> = vec![];
    for child in expansion.children {
        if !children
            .iter()
            .any(|known| known.candidate == child.candidate)
        {
            children.push(child);
        }
    }
    let listed = DecisionPoint {
        kind: expansion.kind,
        candidates: children
            .iter()
            .map(|child| child.candidate.clone())
            .collect(),
    };
    let encoded = encode_candidates(view, &listed).map_err(fault)?;
    let mut kept: Vec<usize> = vec![];
    for (index, candidate) in encoded.iter().enumerate() {
        if !kept.iter().any(|known| encoded[*known] == *candidate) {
            kept.push(index);
        }
    }
    let mut children: Vec<Child> = kept.iter().map(|index| children[*index].clone()).collect();
    let mut point = DecisionPoint {
        kind: expansion.kind,
        candidates: children
            .iter()
            .map(|child| child.candidate.clone())
            .collect(),
    };
    canonicalize(view, &mut point).map_err(fault)?;
    let mut ordered = Vec::with_capacity(children.len());
    for candidate in &point.candidates {
        let index = children
            .iter()
            .position(|child| &child.candidate == candidate)
            .expect("canonicalize reorders the candidates it was given");
        ordered.push(children.swap_remove(index));
    }
    Ok((point, ordered))
}

#[path = "env_adopt.rs"]
mod adopt;
#[path = "env_surgery.rs"]
mod surgery;

pub use surgery::{FaceDownZone, Rewritten};

#[cfg(test)]
#[path = "env_adopt_test.rs"]
mod adopt_test;
#[cfg(test)]
#[path = "env_completing_test.rs"]
mod completing_test;
#[cfg(test)]
#[path = "env_copies_test.rs"]
mod copies_test;
#[cfg(test)]
#[path = "env_faces_test.rs"]
mod faces_test;
#[cfg(test)]
#[path = "env_renew_test.rs"]
mod renew_test;
#[cfg(test)]
#[path = "env_surgery_test.rs"]
mod surgery_test;
