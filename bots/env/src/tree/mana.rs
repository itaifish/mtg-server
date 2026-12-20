//! The mana sub-points of a cost (CR 601.2g, 601.2h): the player activates
//! one mana ability per sub-point, and stops once the mana pool pays the
//! cost. A source is listed when the cost stays payable after it.

use std::iter::repeat_n;

use mtg_bots_contract::view::Candidate;
use mtg_bots_contract::vocab::{CandKind, DecisionKind};
use mtg_engine::action::GameAction;
use mtg_engine::engine::legal_actions::LegalAction;
use mtg_engine::game::ability::AbilityCost;
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::mana::{ManaCost, ManaProduction, ManaType, SpendPurpose, SymbolPayment};
use mtg_engine::game::state::GameState;

use super::parts::ability_part;
use super::{candidate, Build, Child, Ctx, PaidAction, Planned};
use crate::fault::EnvFault;
use crate::oracle::flow::{assignment, payable, Source, Supply, TypeSet};

pub(crate) const KIND: DecisionKind = DecisionKind::ManaSource;

/// Two mana abilities in one class add the same mana with the same costs
/// and side effects, so tapping either leaves equivalent resources.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ManaClass {
    name: String,
    ability: usize,
    produced: String,
}

/// A mana ability the player can activate now.
#[derive(Debug, Clone)]
pub(crate) struct ManaOption {
    pub(crate) object: ObjectId,
    pub(crate) ability: usize,
    produced: Vec<ManaProduction>,
    pub(crate) class: ManaClass,
    /// The ability sacrifices its source, such as an Eldrazi Spawn's.
    sacrifices: bool,
}

impl ManaOption {
    /// The mana this ability adds that may pay for `purpose`.
    fn usable(&self, purpose: &SpendPurpose) -> Vec<ManaType> {
        self.produced
            .iter()
            .filter(|production| {
                production
                    .restriction
                    .as_ref()
                    .is_none_or(|restriction| restriction.allows(purpose))
            })
            .flat_map(|production| {
                repeat_n(
                    production.mana_type,
                    usize::try_from(production.amount).unwrap_or(usize::MAX),
                )
            })
            .collect()
    }

    fn activation(&self) -> GameAction {
        GameAction::ActivateManaAbility {
            object_id: self.object,
            ability_index: self.ability,
            chosen_permanent: None,
            paying_for: None,
        }
    }

    /// The code of the first mana type the ability adds, so two abilities
    /// of one land that add different colors encode differently.
    fn produced_code(&self) -> u32 {
        self.produced.first().map_or(0, |production| {
            u32::from(TypeSet::of(production.mana_type).bits())
        })
    }
}

/// Why a cost (other than tapping or sacrificing the source, or paying
/// life) keeps the oracle from modeling a mana ability.
fn unmodeled_cost(costs: &[AbilityCost], sacrifice_candidates: &[ObjectId]) -> Option<String> {
    if !sacrifice_candidates.is_empty() {
        return Some("a mana ability that sacrifices another permanent".into());
    }
    let once = costs
        .iter()
        .any(|cost| matches!(cost, AbilityCost::TapSelf | AbilityCost::SacrificeSelf));
    if !once {
        return Some("a mana ability the player can activate more than once".into());
    }
    costs
        .iter()
        .find(|cost| {
            !matches!(
                cost,
                AbilityCost::TapSelf | AbilityCost::SacrificeSelf | AbilityCost::PayLife(_)
            )
        })
        .map(|cost| format!("a mana ability with the cost {cost:?}"))
}

/// The mana abilities the player can activate now.
#[derive(Debug, Clone, Default)]
pub(crate) struct ManaSources {
    pub(crate) options: Vec<ManaOption>,
    /// A mana ability the flow cannot model, with the reason.
    pub(crate) unmodeled: Option<(ObjectId, String)>,
}

impl ManaSources {
    pub(crate) fn of(state: &GameState, legal: &[LegalAction]) -> Self {
        let mut sources = Self::default();
        for action in legal {
            let LegalAction::ActivateManaAbility {
                object_id,
                ability_index,
                mana_produced,
                costs,
                sacrifice_candidates,
            } = action
            else {
                continue;
            };
            if let Some(reason) = unmodeled_cost(costs, sacrifice_candidates) {
                sources.unmodeled.get_or_insert((*object_id, reason));
                continue;
            }
            let name = state
                .objects
                .get(object_id)
                .map(|card| card.definition.name.clone())
                .unwrap_or_default();
            sources.options.push(ManaOption {
                object: *object_id,
                ability: *ability_index,
                produced: mana_produced.clone(),
                sacrifices: costs.contains(&AbilityCost::SacrificeSelf),
                class: ManaClass {
                    name,
                    ability: *ability_index,
                    produced: format!("{mana_produced:?}"),
                },
            });
        }
        sources
    }
}

/// The mana in the player's pool that may pay for `purpose`.
pub(crate) fn usable_pool(
    state: &GameState,
    player_id: &str,
    purpose: &SpendPurpose,
) -> Vec<ManaType> {
    let mut pool = vec![];
    let Some(player) = state.get_player(player_id) else {
        return pool;
    };
    let pools = &player.mana_pool;
    let slots = [
        (ManaType::White, &pools.white),
        (ManaType::Blue, &pools.blue),
        (ManaType::Black, &pools.black),
        (ManaType::Red, &pools.red),
        (ManaType::Green, &pools.green),
        (ManaType::Colorless, &pools.colorless),
    ];
    for (mana_type, slot) in slots {
        let amount = usize::try_from(slot.available_for(purpose)).unwrap_or(usize::MAX);
        pool.extend(repeat_n(mana_type, amount));
    }
    pool
}

impl ManaSources {
    /// The most mana the player could have for any cost: the pool, and the
    /// largest ability of each untapped source.
    pub(crate) fn most_mana(&self, state: &GameState, player_id: &str) -> usize {
        let pool: u32 = state.get_player(player_id).map_or(0, |player| {
            let pools = &player.mana_pool;
            [
                &pools.white,
                &pools.blue,
                &pools.black,
                &pools.red,
                &pools.green,
                &pools.colorless,
            ]
            .iter()
            .map(|slot| {
                slot.unrestricted + slot.restricted.iter().map(|mana| mana.amount).sum::<u32>()
            })
            .sum()
        });
        let pool = usize::try_from(pool).unwrap_or(usize::MAX);
        let mut largest: Vec<(ObjectId, u32)> = vec![];
        for option in &self.options {
            let amount: u32 = option
                .produced
                .iter()
                .map(|production| production.amount)
                .sum();
            match largest
                .iter_mut()
                .find(|(object, _)| *object == option.object)
            {
                Some((_, most)) => *most = (*most).max(amount),
                None => largest.push((option.object, amount)),
            }
        }
        let sources: u32 = largest.iter().map(|(_, amount)| amount).sum();
        pool + usize::try_from(sources).unwrap_or(usize::MAX)
    }
}

/// A cost being paid, with the mana abilities activated for it so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Payment {
    pub(crate) cost: ManaCost,
    pub(crate) x: u32,
    pub(crate) purpose: SpendPurpose,
    pub(crate) tapped: Vec<(ObjectId, usize)>,
    /// Permanents the action taps or sacrifices for another cost, such as
    /// Mind Stone for its draw ability, so they cannot make mana for it.
    pub(crate) reserved: Vec<ObjectId>,
    /// The objects the action targets. A mana ability that sacrifices one
    /// of them would make the target illegal, so it is not used.
    pub(crate) protected: Vec<ObjectId>,
}

impl Payment {
    pub(crate) fn new(cost: ManaCost, x: u32, purpose: SpendPurpose) -> Self {
        Self {
            cost,
            x,
            purpose,
            tapped: vec![],
            reserved: vec![],
            protected: vec![],
        }
    }

    /// The payment with `reserved` kept out of the mana sources.
    pub(crate) fn reserving(mut self, reserved: Vec<ObjectId>) -> Self {
        self.reserved = reserved;
        self
    }

    /// The payment with the action's targets kept from sacrifice.
    pub(crate) fn protecting(mut self, protected: Vec<ObjectId>) -> Self {
        self.protected = protected;
        self
    }

    fn is_tapped(&self, object: ObjectId) -> bool {
        self.reserved.contains(&object) || self.tapped.iter().any(|(tapped, _)| *tapped == object)
    }

    /// Whether the payment may still activate this ability.
    fn may_use(&self, option: &ManaOption) -> bool {
        !self.is_tapped(option.object)
            && !(option.sacrifices && self.protected.contains(&option.object))
    }

    fn option<'a>(
        &self,
        ctx: &'a Ctx,
        (object, ability): (ObjectId, usize),
    ) -> Option<&'a ManaOption> {
        ctx.mana
            .options
            .iter()
            .find(|option| option.object == object && option.ability == ability)
    }

    /// The pool's mana that may pay this cost, with the mana of the
    /// abilities activated so far and of `extra`.
    fn pool(&self, ctx: &Ctx, extra: &[&ManaOption]) -> Vec<ManaType> {
        let mut pool = usable_pool(ctx.state, ctx.player(), &self.purpose);
        for tapped in &self.tapped {
            if let Some(option) = self.option(ctx, *tapped) {
                pool.extend(option.usable(&self.purpose));
            }
        }
        for option in extra {
            pool.extend(option.usable(&self.purpose));
        }
        pool
    }

    fn life(&self, ctx: &Ctx) -> i64 {
        ctx.state
            .get_player(ctx.player())
            .map_or(0, |player| i64::from(player.life_total))
    }

    /// The untapped sources, apart from the objects in `skip`, each with
    /// the mana of each of its abilities.
    fn sources(&self, ctx: &Ctx, skip: &[ObjectId]) -> Vec<Source> {
        let mut objects: Vec<ObjectId> = ctx
            .mana
            .options
            .iter()
            .map(|option| option.object)
            .filter(|object| !self.is_tapped(*object) && !skip.contains(object))
            .collect();
        objects.dedup();
        objects
            .into_iter()
            .map(|object| Source {
                bundles: ctx
                    .mana
                    .options
                    .iter()
                    .filter(|option| option.object == object && self.may_use(option))
                    .map(|option| option.usable(&self.purpose))
                    .collect(),
            })
            .collect()
    }

    fn check(&self, ctx: &Ctx, supply: &Supply) -> Result<bool, EnvFault> {
        payable(&self.cost, self.x, supply)
            .map_err(|unmodeled| ctx.unsupported(KIND, None, unmodeled.0))
    }

    fn unmodeled(&self, ctx: &Ctx) -> Result<(), EnvFault> {
        match &ctx.mana.unmodeled {
            Some((object, reason)) => Err(ctx.unsupported(KIND, Some(*object), reason.clone())),
            None => Ok(()),
        }
    }

    /// The explicit payment of the cost from the mana in `player_id`'s pool
    /// now. `None` when the pool cannot pay it or the cost cannot be
    /// modeled.
    pub(crate) fn explicit(
        &self,
        state: &GameState,
        player_id: &str,
    ) -> Option<Vec<SymbolPayment>> {
        let pool = usable_pool(state, player_id, &self.purpose);
        let life = state
            .get_player(player_id)
            .map_or(0, |player| i64::from(player.life_total));
        assignment(&self.cost, self.x, &pool, life).ok().flatten()
    }

    /// Whether the pool, with the mana activated so far, pays the cost.
    pub(crate) fn pool_pays(&self, ctx: &Ctx) -> Result<bool, EnvFault> {
        let supply = Supply {
            pool: self.pool(ctx, &[]),
            sources: vec![],
            life: self.life(ctx),
        };
        self.check(ctx, &supply)
    }

    /// Whether the pool pays the cost once `extra` is activated too.
    pub(crate) fn pays_with(&self, ctx: &Ctx, extra: &[&ManaOption]) -> Result<bool, EnvFault> {
        let supply = Supply {
            pool: self.pool(ctx, extra),
            sources: vec![],
            life: self.life(ctx),
        };
        self.check(ctx, &supply)
    }

    /// Whether the option's object is still untapped for this payment.
    pub(crate) fn is_open(&self, option: &ManaOption) -> bool {
        self.may_use(option)
    }

    /// Whether the option adds mana this cost can spend.
    pub(crate) fn adds_usable(&self, option: &ManaOption) -> bool {
        !option.usable(&self.purpose).is_empty()
    }

    /// Whether the cost can still be paid with every untapped source.
    pub(crate) fn payable(&self, ctx: &Ctx) -> Result<bool, EnvFault> {
        let supply = Supply {
            pool: self.pool(ctx, &[]),
            sources: self.sources(ctx, &[]),
            life: self.life(ctx),
        };
        let payable = self.check(ctx, &supply)?;
        if !payable {
            self.unmodeled(ctx)?;
        }
        Ok(payable)
    }

    fn payable_after(&self, ctx: &Ctx, option: &ManaOption) -> Result<bool, EnvFault> {
        let supply = Supply {
            pool: self.pool(ctx, &[option]),
            sources: self.sources(ctx, &[option.object]),
            life: self.life(ctx),
        };
        self.check(ctx, &supply)
    }

    /// The mana abilities activated so far, as engine actions.
    pub(crate) fn activations(&self, ctx: &Ctx) -> Vec<GameAction> {
        self.tapped
            .iter()
            .filter_map(|tapped| self.option(ctx, *tapped))
            .map(ManaOption::activation)
            .collect()
    }

    /// The untapped mana abilities that keep the cost payable.
    pub(crate) fn options<'a>(&self, ctx: &'a Ctx) -> Result<Vec<&'a ManaOption>, EnvFault> {
        let mut listed = vec![];
        for option in &ctx.mana.options {
            if self.may_use(option) && self.payable_after(ctx, option)? {
                listed.push(option);
            }
        }
        Ok(listed)
    }

    pub(crate) fn tap(&self, option: &ManaOption) -> Self {
        let mut next = self.clone();
        next.tapped.push((option.object, option.ability));
        next
    }

    /// The candidates of this sub-point: stop when the pool pays, or
    /// activate one more source. `finish` gives the engine actions after
    /// the activations, and `wrap` the build after one more activation.
    /// `finish` is the action the payment is for.
    pub(crate) fn children(
        &self,
        ctx: &Ctx,
        finish: &PaidAction,
        wrap: impl Fn(Payment) -> Build,
    ) -> Result<Vec<Child>, EnvFault> {
        let mut children = vec![];
        if self.pool_pays(ctx)? {
            let mut actions: Vec<Planned> = self
                .activations(ctx)
                .into_iter()
                .map(Planned::Engine)
                .collect();
            actions.push(Planned::Paid(Box::new((finish.clone(), self.clone()))));
            children.push(Child::planned(
                candidate(CandKind::Done, [None, None]),
                actions,
            ));
        } else {
            self.unmodeled(ctx)?;
        }
        for option in self.options(ctx)? {
            children.push(Child::build(
                source_candidate(ctx, option)?,
                wrap(self.tap(option)),
            ));
        }
        Ok(children)
    }
}

pub(crate) fn source_candidate(ctx: &Ctx, option: &ManaOption) -> Result<Candidate, EnvFault> {
    let mut source = candidate(
        CandKind::ManaSource,
        [Some(ctx.object(option.object, KIND)?), None],
    );
    source.values.index = option.produced_code();
    source.values.ability = Some(u16::try_from(option.ability).unwrap_or(u16::MAX));
    source.values.part = ability_part(ctx, option.object, option.ability);
    Ok(source)
}

impl PaidAction {
    /// The engine action with no payment, which the engine pays from the
    /// pool by itself.
    pub(crate) fn with_payment_from_pool(&self) -> GameAction {
        match self.with_payment(vec![]) {
            GameAction::CastSpell {
                mut request,
                hold_priority,
            } => {
                request.payment = None;
                GameAction::CastSpell {
                    request,
                    hold_priority,
                }
            }
            other => other,
        }
    }

    /// The engine action with its explicit payment.
    pub(crate) fn with_payment(&self, payment: Vec<SymbolPayment>) -> GameAction {
        match self {
            Self::Cast(request) => {
                let mut request = request.clone();
                request.payment = Some(payment);
                GameAction::CastSpell {
                    request,
                    hold_priority: true,
                }
            }
            Self::Activate {
                object_id,
                ability_index,
                targets,
            } => GameAction::ActivateAbility {
                object_id: *object_id,
                ability_index: *ability_index,
                targets: targets.clone(),
                payment,
                hold_priority: true,
            },
        }
    }
}
