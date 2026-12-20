//! The sub-points of a cast, in the order the engine makes its choices
//! (`engine/actions/cast/announce.rs` and `ask.rs`, CR 601.2b to 601.2h):
//! the way, the modes, the optional and additional costs, X, the targets,
//! the cards a cost uses, and then one mana source per sub-point.
//!
//! The engine asks each choice that is missing from a cast request. The
//! tree previews the request on a copy of the game, turns the engine's
//! question into a sub-point, and fills the answer into the request. The
//! targets of a spell that is not modal are not asked by the engine, so the
//! tree asks them itself once the earlier choices are made.

use mtg_bots_contract::view::Candidate;
use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::engine::actions::cast::{answered_request, preview_cast, CastPreview};
use mtg_engine::engine::legal_actions::TargetRequirement;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::{AlternativeCostKind, CastChoice, CastRequest, CastWay};
use mtg_engine::game::effect::extended::ExtendedAnswer;
use mtg_engine::game::mana::ManaSymbol;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::{AnswerContinuation, DecisionAnswer, DecisionKind as EngineKind};

use super::mana::Payment;
use super::parts::mode_part;
use super::targets::TargetSlots;
use super::{candidate, may_stop, with_index, Build, Child, Ctx, Expansion, PaidAction};
use crate::fault::EnvFault;

/// The most targets a choice can take and still be read as slots in order.
pub(crate) const ORDERED_TARGETS: usize = 2;

/// The way candidate of each alternative cost kind. A kind not listed here
/// is `way_alternative_cost`.
const WAY_KINDS: [(AlternativeCostKind, CandKind); 5] = [
    (AlternativeCostKind::Flashback, CandKind::WayFlashback),
    (AlternativeCostKind::Evoke, CandKind::WayEvoke),
    (AlternativeCostKind::Escape, CandKind::WayEscape),
    (AlternativeCostKind::Dash, CandKind::WayDash),
    (AlternativeCostKind::Warp, CandKind::WayWarp),
];

/// The sub-point kind of each choice the engine asks during a cast.
fn decision_kind(choice: &CastChoice) -> DecisionKind {
    match choice {
        CastChoice::Way { .. } => DecisionKind::CastWay,
        CastChoice::Modes | CastChoice::OfferedModes { .. } => DecisionKind::Mode,
        CastChoice::OptionalCosts { .. } | CastChoice::Splice => DecisionKind::OptionalCost,
        CastChoice::CostObjects
        | CastChoice::Improvise
        | CastChoice::Convoke
        | CastChoice::Sacrifice
        | CastChoice::Casualty => DecisionKind::CostObject,
        CastChoice::X | CastChoice::Replicate => DecisionKind::Number,
        CastChoice::ModeTargets | CastChoice::SpliceTargets => DecisionKind::Target,
    }
}

/// Whether the picks of a target choice are slots in order, rather than a
/// set. The engine asks the targets of a mode as one list, so the tree
/// cannot see whether the slots differ. A mode with up to `ORDERED_TARGETS`
/// targets may have two kinds of slot, such as a creature and a player, so
/// its picks are in order. More targets are the same kind repeated, such as
/// "up to X target cards", and their order is not a choice.
fn is_ordered(choice: &CastChoice, max: usize) -> bool {
    matches!(choice, CastChoice::ModeTargets | CastChoice::SpliceTargets) && max <= ORDERED_TARGETS
}

/// One pick of a choice that takes several.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    Index(u32),
    Target(SpellTarget),
}

/// A choice the engine asked, with the picks made of it so far.
#[derive(Debug, Clone)]
struct Ask {
    kind: EngineKind,
    choice: CastChoice,
    /// The request as the engine left it when it asked.
    request: Box<CastRequest>,
    picks: Vec<Pick>,
}

#[derive(Debug, Clone)]
enum Stage {
    /// The request goes to the engine, which asks the next choice or gives
    /// the cost.
    Run,
    Ask(Ask),
    Targets(Vec<SpellTarget>),
    Mana(Payment),
}

#[derive(Debug, Clone)]
pub(crate) struct CastBuild {
    object: ObjectId,
    request: Box<CastRequest>,
    /// The target slots of a spell that is not modal. A modal spell has
    /// none: the engine asks the targets of its modes.
    slots: TargetSlots,
    stage: Stage,
}

impl CastBuild {
    pub(crate) fn start(
        object: ObjectId,
        requirements: &[TargetRequirement],
        fewest: Option<usize>,
    ) -> Self {
        Self {
            object,
            request: Box::new(CastRequest {
                object_id: object,
                ..CastRequest::default()
            }),
            slots: TargetSlots::of(requirements, fewest),
            stage: Stage::Run,
        }
    }

    pub(crate) fn object(&self) -> ObjectId {
        self.object
    }

    /// Whether this is the payment, where the payment macro may act.
    pub(crate) fn payment(&self) -> Option<&Payment> {
        match &self.stage {
            Stage::Mana(payment) => Some(payment),
            _ => None,
        }
    }

    fn with(&self, request: Box<CastRequest>, stage: Stage) -> Self {
        Self {
            request,
            stage,
            ..self.clone()
        }
    }

    fn needs_targets(&self) -> bool {
        !self.slots.is_empty() && self.request.targets.is_none()
    }

    /// The build at its next concrete stage. A `Run` stage previews the
    /// request on a copy of the game. `None` when the engine refuses it.
    fn settle(&self, ctx: &Ctx) -> Result<Option<Self>, EnvFault> {
        if !matches!(self.stage, Stage::Run) {
            return Ok(Some(self.clone()));
        }
        let key = format!("{:?}{self:?}", ctx.seat);
        if let Some(known) = ctx.memo.borrow().settled.get(&key) {
            return Ok(known.clone());
        }
        let settled = self.preview(ctx)?;
        ctx.memo.borrow_mut().settled.insert(key, settled.clone());
        Ok(settled)
    }

    fn preview(&self, ctx: &Ctx) -> Result<Option<Self>, EnvFault> {
        ctx.spend(DecisionKind::CastWay, Some(self.object))?;
        ctx.memo.borrow_mut().previews += 1;
        let mut copy = ctx.state.clone();
        let mut request = self.request.clone();
        request.asked = false;
        let preview = preview_cast(&mut copy, ctx.player(), *request.clone());
        let stage = match preview {
            Ok(CastPreview::AwaitsChoice) => {
                let Some(decision) = copy.pending_decision else {
                    return Ok(None);
                };
                let AnswerContinuation::Extended(ExtendedAnswer::Cast { request, choice }) =
                    decision.continuation.answer
                else {
                    return Err(ctx.unsupported(
                        DecisionKind::CastWay,
                        Some(self.object),
                        "the cast opened a decision that is not a cast choice",
                    ));
                };
                Stage::Ask(Ask {
                    kind: decision.kind,
                    choice,
                    request,
                    picks: vec![],
                })
            }
            Ok(CastPreview::Ready(_)) | Err(_) if self.needs_targets() => Stage::Targets(vec![]),
            Ok(CastPreview::Ready(cost)) => Stage::Mana(
                Payment::new(cost.total, cost.x, cost.purpose)
                    .protecting(targeted_objects(&request)),
            ),
            Err(_) => return Ok(None),
        };
        Ok(Some(self.with(request, stage)))
    }

    pub(crate) fn settled(&self, ctx: &Ctx) -> Result<Option<Self>, EnvFault> {
        self.settle(ctx)
    }

    /// Layer 2 decides a payment without a search.
    pub(crate) fn shortcut(&self, ctx: &Ctx) -> Result<Option<bool>, EnvFault> {
        let Some(settled) = self.settle(ctx)? else {
            return Ok(Some(false));
        };
        match &settled.stage {
            Stage::Mana(payment) => payment.payable(ctx).map(Some),
            _ => Ok(None),
        }
    }

    /// Whether stopping now decides the choice: a choice of "up to" some
    /// number of objects, as a set, such as Kozilek's Command's "exile up
    /// to X target cards from graveyards". The search assumes another pick
    /// never makes a cast payable or legal when stopping does not, so it
    /// tries only the stop. Without that, a dead X would be searched
    /// through every subset of the cards.
    pub(crate) fn stop_decides(&self, ctx: &Ctx) -> Result<bool, EnvFault> {
        let Some(settled) = self.settle(ctx)? else {
            return Ok(false);
        };
        Ok(match &settled.stage {
            Stage::Ask(ask) => match &ask.kind {
                EngineKind::ChooseObjects { min: 0, max, .. } => {
                    !is_ordered(&ask.choice, *max as usize)
                }
                _ => false,
            },
            _ => false,
        })
    }

    fn submit(&self, ask: &Ask, answer: DecisionAnswer) -> Option<Self> {
        let mut request =
            answered_request(*ask.request.clone(), ask.choice.clone(), answer).ok()?;
        request.asked = false;
        Some(self.with(Box::new(request), Stage::Run))
    }

    fn picked(&self, ask: &Ask, pick: Pick) -> Self {
        let mut ask = ask.clone();
        ask.picks.push(pick);
        self.with(self.request.clone(), Stage::Ask(ask))
    }

    fn answer(ask: &Ask, picks: &[Pick]) -> DecisionAnswer {
        match ask.kind {
            EngineKind::ChooseObjects { .. } => DecisionAnswer::Objects(
                picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Target(target) => Some(target.clone()),
                        Pick::Index(_) => None,
                    })
                    .collect(),
            ),
            _ => DecisionAnswer::Modes(
                picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Index(index) => Some(*index),
                        Pick::Target(_) => None,
                    })
                    .collect(),
            ),
        }
    }

    /// A child that adds `pick`: the answer when it is the last pick the
    /// choice allows, or the next pick otherwise.
    fn pick_child(&self, ask: &Ask, candidate: Candidate, pick: Pick, max: usize) -> Option<Child> {
        let mut picks = ask.picks.clone();
        picks.push(pick.clone());
        if picks.len() >= max {
            let build = self.submit(ask, Self::answer(ask, &picks))?;
            return Some(Child::build(candidate, Build::Cast(build)));
        }
        Some(Child::build(candidate, Build::Cast(self.picked(ask, pick))))
    }

    fn stop_child(&self, ask: &Ask, kind: CandKind) -> Option<Child> {
        let build = self.submit(ask, Self::answer(ask, &ask.picks))?;
        Some(Child::build(
            candidate(kind, [None, None]),
            Build::Cast(build),
        ))
    }

    /// The largest X the player could pay. The engine's question offers X
    /// up to the mana in the pool, since a player there makes the mana
    /// first. The tree asks for mana after X, so it offers every X the mana
    /// in the pool and the untapped sources could pay; the payment
    /// sub-points then decide which X can be paid.
    fn most_x(&self, ctx: &Ctx) -> u32 {
        let x_symbols = ctx
            .state
            .objects
            .get(&self.object)
            .and_then(|card| card.definition.mana_cost.as_ref())
            .map_or(1, |cost| {
                cost.symbols
                    .iter()
                    .filter(|symbol| **symbol == ManaSymbol::X)
                    .count()
            })
            .max(1);
        let most = ctx.mana.most_mana(ctx.state, ctx.player());
        u32::try_from(most / x_symbols).unwrap_or(u32::MAX)
    }

    fn way_kind(&self, ctx: &Ctx, way: CastWay) -> CandKind {
        match way {
            CastWay::Normal => CandKind::WayNormal,
            CastWay::Alternative(index) => ctx
                .state
                .objects
                .get(&self.object)
                .and_then(|card| card.definition.casting.alternative_costs.get(index))
                .and_then(|cost| WAY_KINDS.iter().find(|(kind, _)| *kind == cost.kind))
                .map_or(CandKind::WayAlternativeCost, |(_, way)| *way),
        }
    }

    /// The candidate of option `index` of a choice the engine asked as
    /// modes: a way, a mode or an optional cost.
    fn option_candidate(&self, ctx: &Ctx, choice: &CastChoice, index: u32) -> Candidate {
        let position = index as usize;
        match choice {
            CastChoice::Way { ways } => {
                let way = ways.get(position).copied().unwrap_or(CastWay::Normal);
                with_index(candidate(self.way_kind(ctx, way), [None, None]), index)
            }
            CastChoice::OfferedModes { offered } => {
                let mode = offered.get(position).copied().unwrap_or(index);
                let mut picked = with_index(candidate(CandKind::Mode, [None, None]), mode);
                picked.values.part = mode_part(ctx, self.object, mode);
                picked
            }
            CastChoice::OptionalCosts { indexes } => with_index(
                candidate(CandKind::PayOptionalCost, [None, None]),
                indexes.get(position).copied().unwrap_or(index),
            ),
            _ => {
                let mut picked = with_index(candidate(CandKind::Mode, [None, None]), index);
                picked.values.part = mode_part(ctx, self.object, index);
                picked
            }
        }
    }

    fn object_candidate(
        &self,
        ctx: &Ctx,
        choice: &CastChoice,
        target: &SpellTarget,
    ) -> Result<Candidate, EnvFault> {
        let kind = decision_kind(choice);
        let reference = Some(ctx.target(target, kind)?);
        let cand_kind = match (choice, target) {
            (CastChoice::Splice, _) => CandKind::PayOptionalCost,
            (CastChoice::ModeTargets | CastChoice::SpliceTargets, SpellTarget::Player(_)) => {
                CandKind::TargetPlayer
            }
            (CastChoice::ModeTargets | CastChoice::SpliceTargets, SpellTarget::Object(_)) => {
                CandKind::TargetObject
            }
            _ => CandKind::CostObject,
        };
        Ok(candidate(cand_kind, [reference, None]))
    }

    fn stop_kind(choice: &CastChoice) -> CandKind {
        match choice {
            CastChoice::OptionalCosts { .. } | CastChoice::Splice => CandKind::SkipOptionalCost,
            _ => CandKind::Done,
        }
    }

    fn expand_ask(&self, ctx: &Ctx, ask: &Ask) -> Result<Expansion, EnvFault> {
        let kind = decision_kind(&ask.choice);
        let mut children = vec![];
        match &ask.kind {
            EngineKind::ChooseMode { min, max, options } => {
                let last = ask.picks.iter().rev().find_map(|pick| match pick {
                    Pick::Index(index) => Some(*index),
                    Pick::Target(_) => None,
                });
                let max = *max as usize;
                for index in 0..u32::try_from(options.len()).unwrap_or(u32::MAX) {
                    if last.is_some_and(|last| index <= last) || ask.picks.len() >= max {
                        continue;
                    }
                    let option = self.option_candidate(ctx, &ask.choice, index);
                    children.extend(self.pick_child(ask, option, Pick::Index(index), max));
                }
                if may_stop(ask.picks.len(), *min, max) {
                    children.extend(self.stop_child(ask, Self::stop_kind(&ask.choice)));
                }
            }
            EngineKind::ChooseNumber { min, max } => {
                let max = match ask.choice {
                    CastChoice::X => (*max).max(self.most_x(ctx)),
                    _ => *max,
                };
                for number in *min..=max {
                    let answer = DecisionAnswer::Number(number);
                    let Some(build) = self.submit(ask, answer) else {
                        continue;
                    };
                    let number_candidate =
                        with_index(candidate(CandKind::Number, [None, None]), number);
                    children.push(Child::build(number_candidate, Build::Cast(build)));
                }
            }
            EngineKind::ChooseObjects {
                min,
                max,
                legal,
                allow_repeats,
                ..
            } => {
                let chosen: Vec<&SpellTarget> = ask
                    .picks
                    .iter()
                    .filter_map(|pick| match pick {
                        Pick::Target(target) => Some(target),
                        Pick::Index(_) => None,
                    })
                    .collect();
                let max = *max as usize;
                let last = chosen.last().map(|target| ctx.order_key(target));
                for target in legal {
                    if chosen.len() >= max {
                        break;
                    }
                    let allowed = if is_ordered(&ask.choice, max) {
                        *allow_repeats || !chosen.contains(&target)
                    } else {
                        let key = ctx.order_key(target);
                        last.is_none_or(|last| key > last || (*allow_repeats && key == last))
                    };
                    if !allowed {
                        continue;
                    }
                    let object = self.object_candidate(ctx, &ask.choice, target)?;
                    children.extend(self.pick_child(
                        ask,
                        object,
                        Pick::Target(target.clone()),
                        max,
                    ));
                }
                if may_stop(chosen.len(), *min, max) {
                    children.extend(self.stop_child(ask, Self::stop_kind(&ask.choice)));
                }
            }
            EngineKind::YesNo | EngineKind::OrderObjects { .. } => {
                return Err(ctx.unsupported(
                    kind,
                    Some(self.object),
                    "a cast choice the tree does not model",
                ));
            }
        }
        Ok(Expansion { kind, children })
    }

    fn expand_targets(&self, ctx: &Ctx, chosen: &[SpellTarget]) -> Result<Expansion, EnvFault> {
        let mut children = vec![];
        let last = chosen.len() + 1 >= self.slots.len();
        for (target_candidate, target) in self.slots.next(ctx, chosen, false)? {
            let mut next = chosen.to_vec();
            next.push(target);
            let build = if last {
                let mut request = self.request.clone();
                request.targets = Some(next);
                self.with(request, Stage::Run)
            } else {
                self.with(self.request.clone(), Stage::Targets(next))
            };
            children.push(Child::build(target_candidate, Build::Cast(build)));
        }
        if self.slots.may_stop(chosen) && chosen.len() < self.slots.len() {
            let mut request = self.request.clone();
            request.targets = Some(chosen.to_vec());
            children.push(Child::build(
                candidate(CandKind::Done, [None, None]),
                Build::Cast(self.with(request, Stage::Run)),
            ));
        }
        let children = self
            .slots
            .order(chosen, children, |child| picked_target(child, chosen.len()));
        Ok(Expansion {
            kind: super::targets::KIND,
            children,
        })
    }

    fn expand_mana(&self, ctx: &Ctx, payment: &Payment) -> Result<Expansion, EnvFault> {
        let mut request = self.request.clone();
        request.asked = false;
        let children = payment.children(ctx, &PaidAction::Cast(request), |next| {
            Build::Cast(self.with(self.request.clone(), Stage::Mana(next)))
        })?;
        Ok(Expansion {
            kind: super::mana::KIND,
            children,
        })
    }
}

/// The objects a cast request targets, for its spell and for its modes.
fn targeted_objects(request: &CastRequest) -> Vec<ObjectId> {
    request
        .targets
        .iter()
        .flatten()
        .chain(request.mode_targets.iter().flatten())
        .filter_map(|target| match target {
            SpellTarget::Object(object) => Some(*object),
            SpellTarget::Player(_) => None,
        })
        .collect()
}

/// The target a child of a target sub-point picks for slot `slot`.
fn picked_target(child: &Child, slot: usize) -> Option<SpellTarget> {
    let super::Next::Build(build) = &child.next else {
        return None;
    };
    let Build::Cast(cast) = build.as_ref() else {
        return None;
    };
    match &cast.stage {
        Stage::Targets(chosen) => chosen.get(slot).cloned(),
        _ => cast
            .request
            .targets
            .as_ref()
            .and_then(|targets| targets.get(slot).cloned()),
    }
}

pub(super) fn expand(ctx: &Ctx, build: &CastBuild) -> Result<Option<Expansion>, EnvFault> {
    let Some(settled) = build.settle(ctx)? else {
        return Ok(None);
    };
    let expansion = match &settled.stage {
        Stage::Run => unreachable!("settle leaves no Run stage"),
        Stage::Ask(ask) => settled.expand_ask(ctx, ask)?,
        Stage::Targets(chosen) => settled.expand_targets(ctx, chosen)?,
        Stage::Mana(payment) => settled.expand_mana(ctx, payment)?,
    };
    Ok(Some(expansion))
}
