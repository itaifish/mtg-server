//! CR 608.2g, 601.2g: a spell cast while a spell or ability resolves is
//! cast by the steps of CR 601.2, so its caster may activate mana abilities
//! for its total cost. The engine has no decision that activates a mana
//! ability, so it activates them for the caster:
//! - It taps only for what the mana pool does not pay.
//! - It uses only a mana ability whose one cost is {T} and that does
//!   nothing but add mana that pays for anything. A source that is
//!   sacrificed, or that deals damage to its controller, stays as it is.
//! - It taps as few permanents as pay the cost, and a permanent with fewer
//!   mana abilities before one with more, so a land that adds one color is
//!   tapped before a land that adds either of two.
//!
//! Whether an optional cost is offered reads every mana ability on the
//! battlefield that the player can activate, such as one that sacrifices
//! its source or adds mana that pays only for some spells.

use crate::engine::actions::ability_cost::can_pay_costs;
use crate::engine::actions::activate::mana_produced;
use crate::engine::actions::legality::check_activation_condition;
use crate::engine::actions::mana_ability::produce_mana;
use crate::engine::actions::ActionError;
use crate::game::ability::{AbilityCost, AbilityEffect, ActivatedAbility};
use crate::game::card::ObjectId;
use crate::game::mana::{ManaCost, ManaPool, ManaProduction, SpendPurpose};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::cost::{automatic_payment, mana_amount};

/// A mana ability and the mana it adds now.
type Tap = (ActivatedAbility, Vec<ManaProduction>);

/// An untapped permanent and each mana ability the engine can activate for
/// its controller.
struct Source {
    object_id: ObjectId,
    taps: Vec<Tap>,
}

impl Source {
    fn adds(&self) -> impl Iterator<Item = &Vec<ManaProduction>> {
        self.taps.iter().map(|(_, produced)| produced)
    }

    fn adds_the_same_as(&self, other: &Source) -> bool {
        self.adds().eq(other.adds())
    }
}

/// A permanent to tap and the ability to tap it with.
type Activation = (ObjectId, ActivatedAbility);

/// The mana abilities a plan may use.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// The abilities the engine activates for the caster.
    Automatic,
    /// Every mana ability the caster could activate whose cost is not mana.
    Any,
}

impl Reach {
    fn includes(self, ability: &ActivatedAbility) -> bool {
        match self {
            Reach::Automatic => {
                ability.is_mana_ability
                    && ability.costs == [AbilityCost::TapSelf]
                    && matches!(
                        ability.effect,
                        AbilityEffect::AddMana(_) | AbilityEffect::AddManaConditional { .. }
                    )
            }
            Reach::Any => {
                ability.is_mana_ability
                    && !ability
                        .costs
                        .iter()
                        .any(|cost| matches!(cost, AbilityCost::Mana(_)))
            }
        }
    }

    fn adds(self, production: &ManaProduction, purpose: &SpendPurpose) -> bool {
        match (&production.restriction, self) {
            (None, _) => true,
            (Some(_), Reach::Automatic) => false,
            (Some(restriction), Reach::Any) => restriction.allows(purpose),
        }
    }
}

fn add_to(pool: &mut ManaPool, production: &ManaProduction) {
    match &production.restriction {
        None => pool.add(production.mana_type, production.amount),
        Some(restriction) => {
            pool.add_restricted(production.mana_type, production.amount, restriction.clone());
        }
    }
}

fn taps_of(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    reach: Reach,
    purpose: &SpendPurpose,
) -> Vec<Tap> {
    let controlled = state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.controller() == player_id);
    if !controlled
        || state
            .activated_ability_prohibited(player_id, object_id, true)
            .is_some()
    {
        return vec![];
    }
    // CR 613: the abilities after continuous effects.
    let Some(card) = state.effective_card(object_id) else {
        return vec![];
    };
    card.activated_abilities(ZoneType::Battlefield)
        .into_iter()
        .filter(|ability| reach.includes(ability))
        .filter(|ability| {
            check_activation_condition(state, player_id, object_id, ability).is_ok()
                && can_pay_costs(state, player_id, object_id, &ability.costs).is_ok()
        })
        .map(|ability| {
            let produced = mana_produced(state, player_id, object_id, &ability.effect);
            (ability, produced)
        })
        .filter(|(_, produced)| {
            !produced.is_empty()
                && produced
                    .iter()
                    .all(|production| reach.adds(production, purpose))
        })
        .collect()
}

fn sources(
    state: &GameState,
    player_id: &str,
    reach: Reach,
    purpose: &SpendPurpose,
) -> Vec<Source> {
    let mut sources: Vec<Source> = state
        .battlefield
        .iter()
        .map(|&object_id| Source {
            object_id,
            taps: taps_of(state, player_id, object_id, reach, purpose),
        })
        .filter(|source| !source.taps.is_empty())
        .collect();
    sources.sort_by_key(|source| (source.taps.len(), source.object_id));
    sources
}

/// Taps exactly `count` of `sources` so that `payable` holds for the pool.
fn tap_exactly(
    pool: &ManaPool,
    sources: &[Source],
    count: usize,
    payable: &impl Fn(&ManaPool) -> bool,
) -> Option<Vec<Activation>> {
    if count == 0 {
        return payable(pool).then(Vec::new);
    }
    for (index, source) in sources.iter().enumerate() {
        // A source that adds the same mana as an earlier one gives the same
        // pools, and the earlier one was already tried first.
        if sources[..index]
            .iter()
            .any(|earlier| earlier.adds_the_same_as(source))
        {
            continue;
        }
        for (ability, produced) in &source.taps {
            let mut pool = pool.clone();
            for production in produced {
                add_to(&mut pool, production);
            }
            let rest = tap_exactly(&pool, &sources[index + 1..], count - 1, payable);
            if let Some(mut activations) = rest {
                activations.push((source.object_id, ability.clone()));
                return Some(activations);
            }
        }
    }
    None
}

/// The fewest activations after which the pool pays `cost`. Empty when the
/// pool pays it now, `None` when the pool and the sources do not pay it.
fn plan(
    state: &GameState,
    player_id: &str,
    cost: &ManaCost,
    x: u32,
    purpose: &SpendPurpose,
    reach: Reach,
) -> Option<Vec<Activation>> {
    let pool = &state.get_player(player_id)?.mana_pool;
    let payable = |pool: &ManaPool| automatic_payment(pool, cost, x, purpose).is_ok();
    if payable(pool) {
        return Some(vec![]);
    }
    let sources = sources(state, player_id, reach, purpose);
    // Each activation adds at least one mana, so the cost never takes more
    // activations than it has mana.
    let most = usize::try_from(mana_amount(cost, x))
        .unwrap_or(usize::MAX)
        .min(sources.len());
    (1..=most).find_map(|count| tap_exactly(pool, &sources, count, &payable))
}

/// Whether the mana pool, with the mana abilities the engine can activate
/// for the player, pays `cost`.
pub(super) fn can_pay_with_sources(
    state: &GameState,
    player_id: &str,
    cost: &ManaCost,
    x: u32,
    purpose: &SpendPurpose,
) -> bool {
    plan(state, player_id, cost, x, purpose, Reach::Automatic).is_some()
}

/// Whether the mana pool, with every mana ability on the battlefield that
/// the player could activate for mana, pays `cost`.
pub(super) fn can_pay_with_any_mana_ability(
    state: &GameState,
    player_id: &str,
    cost: &ManaCost,
    x: u32,
    purpose: &SpendPurpose,
) -> bool {
    plan(state, player_id, cost, x, purpose, Reach::Any).is_some()
}

/// Activates the mana abilities the pool needs to pay `cost`. Returns the
/// game as it was before them, or `None` when no ability was activated:
/// the pool pays the cost, or the sources do not make it payable.
pub(super) fn tap_sources_for(
    state: &mut GameState,
    player_id: &str,
    cost: &ManaCost,
    x: u32,
    purpose: &SpendPurpose,
) -> Result<Option<GameState>, ActionError> {
    let activations =
        plan(state, player_id, cost, x, purpose, Reach::Automatic).unwrap_or_default();
    if activations.is_empty() {
        return Ok(None);
    }
    let before = state.clone();
    for (object_id, ability) in activations {
        if let Err(error) = produce_mana(state, player_id, object_id, &ability) {
            *state = before;
            return Err(error);
        }
    }
    Ok(Some(before))
}
