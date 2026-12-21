//! The decision tree of one player action. An action is built one sub-point
//! at a time (a `Build`): at each sub-point the tree lists every candidate
//! that has a completion the engine accepts, and a completed path becomes
//! the engine actions to apply.

use std::cell::RefCell;
use std::collections::HashMap;

use mtg_bots_contract::ids::Tables;
use mtg_bots_contract::view::{Candidate, CandidateValues, Ref};
use mtg_bots_contract::vocab::{CandKind, DecisionKind, Seat};
use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::{for_player, LegalAction};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::GameState;

use crate::fault::{EnvFault, FaultContext};
use crate::handles::SeatHandles;
use crate::oracle::Budget;
use crate::seats::Seats;

mod activate;
mod answer;
mod card_names;
mod cast;
mod combat;
mod mana;
mod parts;
mod priority;
mod targets;

pub(crate) use activate::ActivateBuild;
pub(crate) use answer::AnswerBuild;
pub(crate) use cast::CastBuild;
pub(crate) use combat::{AttackBuild, BlockBuild};
pub(crate) use mana::{ManaClass, ManaOption, ManaSources, Payment};

/// The action a player is building, at its current sub-point.
#[derive(Debug, Clone)]
pub(crate) enum Build {
    Priority,
    Cast(CastBuild),
    Activate(ActivateBuild),
    Answer(AnswerBuild),
    Attack(AttackBuild),
    Block(BlockBuild),
}

impl Build {
    /// The build at a concrete sub-point. A cast that has not yet been
    /// previewed is previewed now.
    pub(crate) fn settled(self, ctx: &Ctx) -> Result<Self, EnvFault> {
        match self {
            Self::Cast(cast) => {
                let object = cast.object();
                cast.settled(ctx)?
                    .map(Self::Cast)
                    .ok_or_else(|| EnvFault::DeadEnd {
                        context: ctx.context(DecisionKind::CastWay, Some(object)),
                        reason: "the engine refused a cast the oracle listed".into(),
                    })
            }
            other => Ok(other),
        }
    }
}

/// An action whose mana payment is worked out once the mana abilities
/// before it are activated, from the mana then in the pool. The engine
/// takes the payment explicitly, one entry per cost symbol.
#[derive(Debug, Clone)]
pub(crate) enum PaidAction {
    Cast(Box<CastRequest>),
    Activate {
        object_id: ObjectId,
        ability_index: usize,
        targets: Vec<SpellTarget>,
    },
}

/// One engine action of a completed path.
#[derive(Debug, Clone)]
pub(crate) enum Planned {
    Engine(GameAction),
    Paid(Box<(PaidAction, Payment)>),
}

impl Planned {
    /// The engine action this logs. A paid action is logged with an
    /// explicit payment, or with the payment left to the engine when the
    /// engine refuses that one, so only the payment can differ.
    pub(crate) fn action(&self) -> GameAction {
        match self {
            Self::Engine(action) => action.clone(),
            Self::Paid(paid) => paid.0.with_payment_from_pool(),
        }
    }
}

/// Where a candidate leads.
#[derive(Debug, Clone)]
pub(crate) enum Next {
    Build(Box<Build>),
    /// The action is complete. The acting player takes these actions in
    /// order.
    Complete(Vec<Planned>),
}

#[derive(Debug, Clone)]
pub(crate) struct Child {
    pub(crate) candidate: Candidate,
    pub(crate) next: Next,
}

impl Child {
    pub(crate) fn build(candidate: Candidate, build: Build) -> Self {
        Self {
            candidate,
            next: Next::Build(Box::new(build)),
        }
    }

    pub(crate) fn complete(candidate: Candidate, actions: Vec<GameAction>) -> Self {
        Self {
            candidate,
            next: Next::Complete(actions.into_iter().map(Planned::Engine).collect()),
        }
    }

    pub(crate) fn planned(candidate: Candidate, actions: Vec<Planned>) -> Self {
        Self {
            candidate,
            next: Next::Complete(actions),
        }
    }
}

/// One sub-point with its raw candidates, before the oracle drops the ones
/// with no accepted completion.
#[derive(Debug, Clone)]
pub(crate) struct Expansion {
    pub(crate) kind: DecisionKind,
    pub(crate) children: Vec<Child>,
}

/// What the oracle learned about casts in the current game state: the
/// engine's preview of each request, and which builds have an accepted
/// completion. The environment clears it whenever the game changes.
#[derive(Debug, Clone, Default)]
pub(crate) struct Memo {
    pub(crate) settled: HashMap<String, Option<CastBuild>>,
    pub(crate) completable: HashMap<String, bool>,
    /// Each seat's legal actions, indexed by `Seat::index`.
    legal: [Option<Vec<LegalAction>>; 2],
    /// The previews run since the environment started, for the bench.
    pub(crate) previews: u64,
}

impl Memo {
    pub(crate) fn clear(&mut self) {
        self.settled.clear();
        self.completable.clear();
        self.legal = Default::default();
    }
}

/// The legal actions of `player_id` in the game the memo belongs to. A
/// player with no seat is not remembered.
pub(crate) fn legal_actions(
    state: &GameState,
    seats: &Seats,
    player_id: &str,
    memo: &RefCell<Memo>,
) -> Vec<LegalAction> {
    let Some(seat) = seats.seat_of(player_id) else {
        return for_player(state, player_id);
    };
    if let Some(known) = &memo.borrow().legal[seat.index()] {
        return known.clone();
    }
    let legal = for_player(state, player_id);
    memo.borrow_mut().legal[seat.index()] = Some(legal.clone());
    legal
}

/// Everything a sub-point reads: the game, the acting seat and its handles,
/// the legal actions of that seat, and the oracle budget.
pub(crate) struct Ctx<'a> {
    pub(crate) state: &'a GameState,
    pub(crate) seats: &'a Seats,
    pub(crate) seat: Seat,
    pub(crate) handles: &'a SeatHandles,
    pub(crate) tables: &'a Tables,
    pub(crate) legal: Vec<LegalAction>,
    pub(crate) mana: ManaSources,
    pub(crate) budget: Budget,
    pub(crate) memo: &'a RefCell<Memo>,
}

impl<'a> Ctx<'a> {
    /// A context for `seat`, whose legal actions in `state` are `legal`.
    pub(crate) fn new(
        state: &'a GameState,
        seats: &'a Seats,
        seat: Seat,
        handles: &'a SeatHandles,
        tables: &'a Tables,
        (budget, memo): (u32, &'a RefCell<Memo>),
        legal: Vec<LegalAction>,
    ) -> Self {
        let mana = ManaSources::of(state, &legal);
        Self {
            state,
            seats,
            seat,
            handles,
            tables,
            legal,
            mana,
            budget: Budget::new(budget),
            memo,
        }
    }

    pub(crate) fn player(&self) -> &str {
        self.seats.id(self.seat)
    }

    pub(crate) fn context(&self, decision: DecisionKind, card: Option<ObjectId>) -> FaultContext {
        FaultContext {
            seat: self.seat,
            card: card
                .and_then(|id| self.state.objects.get(&id))
                .map(|card| card.definition.name.clone()),
            decision,
        }
    }

    pub(crate) fn unsupported(
        &self,
        decision: DecisionKind,
        card: Option<ObjectId>,
        reason: impl Into<String>,
    ) -> EnvFault {
        EnvFault::OracleUnsupported {
            context: self.context(decision, card),
            reason: reason.into(),
        }
    }

    /// Takes one search node, or fails once the point's budget is spent.
    pub(crate) fn spend(
        &self,
        decision: DecisionKind,
        card: Option<ObjectId>,
    ) -> Result<(), EnvFault> {
        if self.budget.spend() {
            Ok(())
        } else {
            Err(EnvFault::OracleBudget {
                context: self.context(decision, card),
            })
        }
    }

    /// The acting seat's reference to an object it can see.
    pub(crate) fn object(&self, id: ObjectId, decision: DecisionKind) -> Result<Ref, EnvFault> {
        self.handles.handle(id).map(Ref::Object).ok_or_else(|| {
            self.unsupported(
                decision,
                Some(id),
                "a candidate names an object the seat cannot see",
            )
        })
    }

    pub(crate) fn target(
        &self,
        target: &SpellTarget,
        decision: DecisionKind,
    ) -> Result<Ref, EnvFault> {
        match target {
            SpellTarget::Object(id) => self.object(*id, decision),
            SpellTarget::Player(player_id) => self
                .seats
                .seat_of(player_id)
                .map(Ref::Player)
                .ok_or_else(|| {
                    self.unsupported(decision, None, "a candidate names a player not in the game")
                }),
        }
    }

    /// An order of targets that depends on public facts only: players in
    /// seat order, then objects by the acting seat's handle.
    pub(crate) fn order_key(&self, target: &SpellTarget) -> (u8, u32) {
        match target {
            SpellTarget::Player(player_id) => (
                0,
                self.seats.seat_of(player_id).map_or(u32::MAX, |seat| {
                    u32::try_from(seat.index()).unwrap_or(u32::MAX)
                }),
            ),
            SpellTarget::Object(id) => (
                1,
                self.handles.handle(*id).map_or(u32::MAX, |handle| handle.0),
            ),
        }
    }
}

pub(crate) fn candidate(kind: CandKind, refs: [Option<Ref>; 2]) -> Candidate {
    Candidate {
        kind,
        card: None,
        refs,
        values: CandidateValues::default(),
    }
}

/// Whether a choice of between `min` and `max` picks may stop after
/// `picked`. Once `max` picks are made the last pick already answered, so
/// only a choice that takes no pick at all, such as a look at the top card,
/// stops at `max`.
pub(crate) fn may_stop(picked: usize, min: u32, max: usize) -> bool {
    picked >= min as usize && (picked < max || max == 0)
}

pub(crate) fn with_index(mut candidate: Candidate, index: u32) -> Candidate {
    candidate.values.index = index;
    candidate
}

/// The raw candidates of the build's current sub-point. `None` when the
/// build has no accepted completion.
fn expand(ctx: &Ctx, build: &Build) -> Result<Option<Expansion>, EnvFault> {
    match build {
        Build::Priority => priority::expand(ctx).map(Some),
        Build::Cast(cast) => cast::expand(ctx, cast),
        Build::Activate(activate) => activate::expand(ctx, activate).map(Some),
        Build::Answer(answer) => answer::expand(ctx, answer).map(Some),
        Build::Attack(attack) => combat::expand_attack(ctx, attack).map(Some),
        Build::Block(block) => combat::expand_block(ctx, block).map(Some),
    }
}

/// Whether the build has a completion the engine accepts.
pub(crate) fn completable(ctx: &Ctx, build: &Build) -> Result<bool, EnvFault> {
    let key = matches!(build, Build::Cast(_)).then(|| format!("{:?}{build:?}", ctx.seat));
    if let Some(known) = key
        .as_ref()
        .and_then(|key| ctx.memo.borrow().completable.get(key).copied())
    {
        return Ok(known);
    }
    let accepted = search(ctx, build)?;
    if let Some(key) = key {
        ctx.memo.borrow_mut().completable.insert(key, accepted);
    }
    Ok(accepted)
}

fn search(ctx: &Ctx, build: &Build) -> Result<bool, EnvFault> {
    if let Some(payable) = shortcut(ctx, build)? {
        return Ok(payable);
    }
    let Some(expansion) = expand(ctx, build)? else {
        return Ok(false);
    };
    ctx.spend(expansion.kind, None)?;
    let stop_decides = match build {
        Build::Cast(cast) => cast.stop_decides(ctx)?,
        _ => false,
    };
    if stop_decides {
        let stop = expansion
            .children
            .iter()
            .find(|child| STOP_KINDS.contains(&child.candidate.kind));
        return match stop.map(|child| &child.next) {
            Some(Next::Build(next)) => completable(ctx, next),
            Some(Next::Complete(_)) => Ok(true),
            None => Ok(false),
        };
    }
    for child in expansion.children {
        let accepted = match &child.next {
            Next::Complete(_) => true,
            Next::Build(next) => completable(ctx, next)?,
        };
        if accepted {
            return Ok(true);
        }
    }
    Ok(false)
}

/// The candidates that end a choice of several picks.
const STOP_KINDS: [CandKind; 2] = [CandKind::Done, CandKind::SkipOptionalCost];

/// A build whose completability a layer decides without a search: a mana
/// payment (layer 2), the structure of a decision with no costs, and a
/// declaration of attackers or blockers that may stop where it is.
///
/// Without the combat cases, the search for a declaration goes one pick at
/// a time to the end of the list, and each pick expands and checks every
/// pair of blocker and attacker. In a Ruby Storm mirror with many tokens,
/// one declaration of blockers ran for more than 25 minutes.
fn shortcut(ctx: &Ctx, build: &Build) -> Result<Option<bool>, EnvFault> {
    match build {
        Build::Cast(cast) => cast.shortcut(ctx),
        Build::Activate(activate) => activate.shortcut(ctx),
        Build::Attack(attack) => Ok(attack.may_stop().then_some(true)),
        Build::Block(block) => Ok(block.may_stop().then_some(true)),
        Build::Priority | Build::Answer(_) => Ok(None),
    }
}

/// The candidates of the build's current sub-point that have an accepted
/// completion.
pub(crate) fn listed(ctx: &Ctx, build: &Build) -> Result<Expansion, EnvFault> {
    let Some(expansion) = expand(ctx, build)? else {
        return Ok(Expansion {
            kind: DecisionKind::PriorityAction,
            children: vec![],
        });
    };
    let mut children = vec![];
    for child in expansion.children {
        let accepted = match &child.next {
            Next::Complete(_) => true,
            Next::Build(next) => completable(ctx, next)?,
        };
        if accepted {
            children.push(child);
        }
    }
    Ok(Expansion {
        kind: expansion.kind,
        children,
    })
}

/// The action that opens next: the seat that takes it, its first build,
/// and the legal actions of that seat, so the caller does not list them
/// again.
pub(crate) struct Opening {
    pub(crate) seat: Seat,
    pub(crate) build: Build,
    pub(crate) legal: Vec<LegalAction>,
}

/// The build that opens the next action, and the seat that takes it:
/// the answer to a pending decision, a declaration of blockers or
/// attackers, or a priority action.
pub(crate) fn root(state: &GameState, seats: &Seats, memo: &RefCell<Memo>) -> Option<Opening> {
    if let Some(decision) = &state.pending_decision {
        return Some(Opening {
            seat: seats.seat_of(&decision.player_id)?,
            build: Build::Answer(AnswerBuild::new(decision)),
            legal: legal_actions(state, seats, &decision.player_id, memo),
        });
    }
    let player_id = state.priority_player().id.clone();
    let mut priority_actions = None;
    for living in &state.living_turn_order {
        let actions = legal_actions(state, seats, living, memo);
        let blocks = actions.iter().find_map(|action| match action {
            LegalAction::DeclareBlockers { options } => Some(options.clone()),
            _ => None,
        });
        if let Some(options) = blocks {
            return Some(Opening {
                seat: seats.seat_of(living)?,
                build: Build::Block(BlockBuild::new(options)),
                legal: actions,
            });
        }
        if *living == player_id {
            priority_actions = Some(actions);
        }
    }
    let seat = seats.seat_of(&player_id)?;
    let actions = priority_actions.unwrap_or_else(|| legal_actions(state, seats, &player_id, memo));
    let attack = actions.iter().find_map(|action| match action {
        LegalAction::DeclareAttackers {
            attack_targets,
            attackers,
        } => Some((attack_targets.clone(), attackers.clone())),
        _ => None,
    });
    if let Some((targets, attackers)) = attack {
        let may_pass = actions.contains(&LegalAction::PassPriority);
        return Some(Opening {
            seat,
            build: Build::Attack(AttackBuild::new(attackers, targets, may_pass)),
            legal: actions,
        });
    }
    Some(Opening {
        seat,
        build: Build::Priority,
        legal: actions,
    })
}
