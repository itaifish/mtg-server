//! The sub-points of an activated ability that is not a mana ability
//! (CR 602.2): the targets, then one mana source per sub-point. A cost that
//! sacrifices or discards chosen cards is asked by the engine after the
//! activation, as a decision.

use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::engine::legal_actions::TargetRequirement;
use mtg_engine::game::ability::AbilityCost;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::mana::{ManaCost, ManaSymbol};
use mtg_engine::game::stack::SpellTarget;

use super::mana::Payment;
use super::targets::TargetSlots;
use super::{candidate, Build, Child, Ctx, Expansion, PaidAction};
use crate::fault::EnvFault;

#[derive(Debug, Clone)]
enum Stage {
    Targets(Vec<SpellTarget>),
    Mana(Vec<SpellTarget>, Payment),
}

#[derive(Debug, Clone)]
pub(crate) struct ActivateBuild {
    object: ObjectId,
    ability: usize,
    slots: TargetSlots,
    /// The ability's mana cost, or `None` for a cost with X, whose X the
    /// activation reads from an explicit payment the tree does not build.
    cost: Option<ManaCost>,
    /// The cost taps, sacrifices or exiles the source, so the source cannot
    /// also make mana for the cost.
    uses_source: bool,
    stage: Stage,
}

impl ActivateBuild {
    pub(crate) fn start(
        ctx: &Ctx,
        object: ObjectId,
        ability: usize,
        (requirements, fewest): (&[TargetRequirement], Option<usize>),
        costs: &[AbilityCost],
    ) -> Result<Self, EnvFault> {
        let symbols: Vec<ManaSymbol> = costs
            .iter()
            .filter_map(|cost| match cost {
                AbilityCost::Mana(mana) => Some(mana.symbols.iter().copied()),
                _ => None,
            })
            .flatten()
            .collect();
        let cost = (!symbols.contains(&ManaSymbol::X)).then_some(ManaCost { symbols });
        let uses_source = costs.iter().any(|cost| {
            matches!(
                cost,
                AbilityCost::TapSelf | AbilityCost::SacrificeSelf | AbilityCost::ExileSelf
            )
        });
        let mut build = Self {
            object,
            ability,
            slots: TargetSlots::of(requirements, fewest),
            cost,
            uses_source,
            stage: Stage::Targets(vec![]),
        };
        if build.slots.is_empty() {
            build.stage = Stage::Mana(vec![], build.new_payment(ctx));
        }
        Ok(build)
    }

    fn new_payment(&self, ctx: &Ctx) -> Payment {
        let payment = Payment::new(
            self.cost.clone().unwrap_or(ManaCost { symbols: vec![] }),
            0,
            ctx.state.ability_purpose(self.object),
        );
        let reserved = if self.uses_source {
            vec![self.object]
        } else {
            vec![]
        };
        payment.reserving(reserved)
    }

    pub(crate) fn object(&self) -> ObjectId {
        self.object
    }

    pub(crate) fn payment(&self) -> Option<&Payment> {
        match &self.stage {
            Stage::Mana(_, payment) => Some(payment),
            Stage::Targets(_) => None,
        }
    }

    fn with(&self, stage: Stage) -> Self {
        Self {
            stage,
            ..self.clone()
        }
    }

    fn check_cost(&self, ctx: &Ctx) -> Result<(), EnvFault> {
        match self.cost {
            Some(_) => Ok(()),
            None => Err(ctx.unsupported(
                DecisionKind::Number,
                Some(self.object),
                "an activated ability with X in its cost",
            )),
        }
    }

    pub(crate) fn shortcut(&self, ctx: &Ctx) -> Result<Option<bool>, EnvFault> {
        match &self.stage {
            Stage::Mana(_, payment) => {
                self.check_cost(ctx)?;
                payment.payable(ctx).map(Some)
            }
            Stage::Targets(chosen) if !self.slots.can_finish_different(chosen) => Ok(Some(false)),
            Stage::Targets(_) => Ok(None),
        }
    }

    fn after_targets(&self, ctx: &Ctx, targets: Vec<SpellTarget>) -> Self {
        let protected = targets
            .iter()
            .filter_map(|target| match target {
                SpellTarget::Object(object) => Some(*object),
                SpellTarget::Player(_) => None,
            })
            .collect();
        let payment = self.new_payment(ctx).protecting(protected);
        self.with(Stage::Mana(targets, payment))
    }

    fn expand_targets(&self, ctx: &Ctx, chosen: &[SpellTarget]) -> Result<Expansion, EnvFault> {
        let mut children = vec![];
        let last = chosen.len() + 1 >= self.slots.len();
        for (target_candidate, target) in self.slots.next(ctx, chosen, true)? {
            let mut next = chosen.to_vec();
            next.push(target);
            let build = if last {
                self.after_targets(ctx, next)
            } else {
                self.with(Stage::Targets(next))
            };
            children.push(Child::build(target_candidate, Build::Activate(build)));
        }
        if self.slots.may_stop(chosen) && chosen.len() < self.slots.len() {
            children.push(Child::build(
                candidate(CandKind::Done, [None, None]),
                Build::Activate(self.after_targets(ctx, chosen.to_vec())),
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

    fn expand_mana(
        &self,
        ctx: &Ctx,
        targets: &[SpellTarget],
        payment: &Payment,
    ) -> Result<Expansion, EnvFault> {
        self.check_cost(ctx)?;
        let activation = PaidAction::Activate {
            object_id: self.object,
            ability_index: self.ability,
            targets: targets.to_vec(),
        };
        let children = payment.children(ctx, &activation, |next| {
            Build::Activate(self.with(Stage::Mana(targets.to_vec(), next)))
        })?;
        Ok(Expansion {
            kind: super::mana::KIND,
            children,
        })
    }
}

fn picked_target(child: &Child, slot: usize) -> Option<SpellTarget> {
    let super::Next::Build(build) = &child.next else {
        return None;
    };
    let Build::Activate(activate) = build.as_ref() else {
        return None;
    };
    match &activate.stage {
        Stage::Targets(chosen) | Stage::Mana(chosen, _) => chosen.get(slot).cloned(),
    }
}

pub(super) fn expand(ctx: &Ctx, build: &ActivateBuild) -> Result<Expansion, EnvFault> {
    match &build.stage {
        Stage::Targets(chosen) => build.expand_targets(ctx, chosen),
        Stage::Mana(targets, payment) => build.expand_mana(ctx, targets, payment),
    }
}
