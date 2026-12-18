use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{
    AdditionalCost, AlternativeCost, CastWay, CastingRules, CostComponent, ExileRequirement,
};
use crate::game::effect::Filter;
use crate::game::mana::{
    Color, ManaCost, ManaPool, ManaSymbol, PaymentError, SpendPurpose, SymbolPayment,
};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::super::legality::{illegal, NO_MANA_COST};
use super::super::ActionError;
use super::cost::{
    automatic_payment, life_paid_symbols, reduce_generic, total_cost,
    with_entries_for_zero_symbols, without_life_paid_symbols, x_as_generic, PHYREXIAN_LIFE,
};

const NO_LIFE_SYMBOLS: u32 = 0;

/// The costs that the chosen way and optional costs commit the caster to.
pub(super) struct ChosenCosts<'a> {
    pub(super) alternative: Option<&'a AlternativeCost>,
    pub(super) paid: Vec<&'a AdditionalCost>,
    pub(super) components: Vec<&'a CostComponent>,
}

impl<'a> ChosenCosts<'a> {
    pub(super) fn new(rules: &'a CastingRules, way: CastWay, optional_costs: &[u32]) -> Self {
        let paid: Vec<&AdditionalCost> = (0..)
            .zip(&rules.additional_costs)
            .filter(|(index, cost)| !cost.optional || optional_costs.contains(index))
            .map(|(_, cost)| cost)
            .collect();
        let alternative = match way {
            CastWay::Normal => None,
            CastWay::Alternative(index) => rules.alternative_costs.get(index),
        };
        let components = alternative
            .iter()
            .flat_map(|cost| &cost.components)
            .chain(paid.iter().copied().flat_map(|cost| &cost.components))
            .collect();
        Self {
            alternative,
            paid,
            components,
        }
    }

    /// CR 702.138a, 701.59a: what the cards exiled from the graveyard must
    /// add up to.
    pub(super) fn exile_requirement(&self) -> Option<ExileRequirement> {
        self.components
            .iter()
            .find_map(|component| component.exile_requirement())
    }

    /// CR 701.21a: how many permanents the costs sacrifice, and the filters
    /// they must pass.
    pub(super) fn sacrifice(&self) -> Option<(u32, &'a [Filter])> {
        self.components
            .iter()
            .find_map(|component| match component {
                CostComponent::Sacrifice { count, filters } => Some((*count, filters.as_slice())),
                _ => None,
            })
    }

    /// The colors each card exiled from the hand for the cost must have one
    /// of, and how many cards are exiled: one for each such component.
    pub(super) fn hand_exile(&self) -> Option<(&'a [Color], u32)> {
        let colors = self
            .components
            .iter()
            .find_map(|component| match component {
                CostComponent::ExileFromHand { colors } => Some(colors.as_slice()),
                _ => None,
            })?;
        let count = self
            .components
            .iter()
            .filter(|component| matches!(component, CostComponent::ExileFromHand { .. }))
            .count();
        Some((colors, u32::try_from(count).unwrap_or(u32::MAX)))
    }

    /// The colors of the cards the caster may exile from the hand for a
    /// lower cost, and the generic mana each one takes off.
    pub(super) fn hand_exile_for_reduction(&self) -> Option<(&'a [Color], u32)> {
        self.components
            .iter()
            .find_map(|component| match component {
                CostComponent::ExileAnyNumberFromHand {
                    colors,
                    generic_each,
                } => Some((colors.as_slice(), *generic_each)),
                _ => None,
            })
    }

    /// CR 701.9a: how many cards the costs discard.
    pub(super) fn discard(&self) -> Option<u32> {
        self.components
            .iter()
            .find_map(|component| match component {
                CostComponent::Discard(count) | CostComponent::DiscardLand(count) => Some(*count),
                _ => None,
            })
    }

    /// CR 702.81a: whether the discarded cards must be land cards.
    pub(super) fn discards_lands(&self) -> bool {
        self.components
            .iter()
            .any(|component| matches!(component, CostComponent::DiscardLand(_)))
    }

    fn life(&self, x: u32) -> u32 {
        self.components
            .iter()
            .map(|component| match component {
                CostComponent::PayLife(amount) => *amount,
                CostComponent::PayLifeX => x,
                _ => 0,
            })
            .sum()
    }

    /// The life the caster pays: the Phyrexian symbols paid with life and
    /// the life components of the costs.
    pub(super) fn life_to_pay(&self, total: &ManaCost, payments: &[SymbolPayment], x: u32) -> u32 {
        life_paid_symbols(total, payments) * PHYREXIAN_LIFE + self.life(x)
    }
}

/// The mana cost before CR 601.2f adds or removes mana: the alternative
/// cost, the cost of the chosen modes, or the mana cost, plus the mana of
/// the additional costs.
pub(super) fn base_cost(
    state: &GameState,
    player_id: &str,
    definition: &CardDefinition,
    object_id: ObjectId,
    costs: &ChosenCosts,
    chosen_modes: &[u32],
) -> Result<ManaCost, ActionError> {
    let mut base = if state.may_cast_free_from_exile(player_id, object_id) {
        ManaCost { symbols: vec![] }
    } else {
        match costs.alternative {
            Some(cost) => cost.mana.clone(),
            None => definition
                .casting
                .mode_cost(chosen_modes)
                .or_else(|| definition.mana_cost.clone())
                .ok_or_else(|| illegal(NO_MANA_COST))?,
        }
    };
    for cost in &costs.paid {
        if let Some(mana) = &cost.mana {
            base.symbols.extend(mana.symbols.iter().copied());
        }
    }
    Ok(base)
}

/// What the caster pays the cost of a spell with.
pub(super) struct Payment<'a> {
    /// The mana cost or alternative cost plus the additional costs.
    pub(super) base: &'a ManaCost,
    pub(super) x: u32,
    /// The payment sent with the action, if the cast asked no decision.
    pub(super) explicit: Option<Vec<SymbolPayment>>,
    /// CR 601.2f: the chosen targets lowered `base`. The legal action lists
    /// the cost with and without that reduction, and a client can send a
    /// payment for either one.
    pub(super) reduced_for_targets: bool,
    pub(super) generic_off: GenericOff,
}

/// CR 105.1: the order of the colors in `ColoredOff`.
pub(super) const COLOR_ORDER: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

/// How many colored mana symbols of each color, in `COLOR_ORDER`, are paid
/// without mana.
pub(super) type ColoredOff = [u32; COLOR_ORDER.len()];

/// The mana that choices made while casting take off the total cost.
#[derive(Clone, Copy, Default)]
pub(super) struct GenericOff {
    /// CR 601.2f: a reduction such as "{2} less for each card exiled". It
    /// applies before a cost floor such as Trinisphere's.
    pub(super) reduction: u32,
    /// CR 702.126a, 702.66a: the generic mana that the artifacts tapped
    /// for improvise and the cards exiled for delve pay for. They pay
    /// after the cost floor, since they do not reduce the cost.
    pub(super) paid: u32,
    /// CR 702.51a: the colored mana that creatures tapped for convoke pay
    /// for.
    pub(super) colored: ColoredOff,
}

/// The objects that pay the parts of a cost that are not mana or life.
pub(super) struct CostObjects {
    /// CR 702.138a: the cards exiled from the graveyard, or from the hand
    /// for a cost such as "exile a white card from your hand".
    pub(super) exiled: Vec<ObjectId>,
    /// CR 702.126a: the artifacts tapped for improvise.
    pub(super) tapped: Vec<ObjectId>,
    /// CR 701.21a
    pub(super) sacrificed: Vec<ObjectId>,
    /// CR 701.9a
    pub(super) discarded: Vec<ObjectId>,
}

/// CR 702.56a: the replicate cost is added once for each time it is paid.
pub(super) fn add_replicate_costs(base: &mut ManaCost, rules: &CastingRules, times: u32) {
    let Some(replicate) = &rules.replicate else {
        return;
    };
    for _ in 0..times {
        base.symbols.extend(replicate.symbols.iter().copied());
    }
}

/// CR 601.2f: the total cost when `life_symbols` Phyrexian symbols are paid
/// with life, less the generic mana in `off`.
fn total_left_for_mana(
    state: &GameState,
    player_id: &str,
    definition: &CardDefinition,
    base: &ManaCost,
    x: u32,
    off: GenericOff,
    life_symbols: u32,
) -> ManaCost {
    let mut total = total_cost(
        state,
        player_id,
        definition,
        base,
        x,
        life_symbols,
        off.reduction,
    );
    if off.paid > 0 {
        x_as_generic(&mut total, x);
    }
    reduce_generic(&mut total, off.paid);
    remove_colored(&mut total, off.colored);
    total
}

/// CR 702.51a: takes the colored symbols that convoke paid for off the
/// cost.
fn remove_colored(cost: &mut ManaCost, colored: ColoredOff) {
    for (color, count) in COLOR_ORDER.iter().zip(colored) {
        for _ in 0..count {
            let symbol = ManaSymbol::Colored(*color);
            if let Some(position) = cost.symbols.iter().position(|listed| *listed == symbol) {
                cost.symbols.remove(position);
            }
        }
    }
}

/// CR 601.2f: the total cost that the pool pays when no payment is sent
/// and no Phyrexian symbol is paid with life.
pub(super) fn total_from_pool(
    state: &GameState,
    player_id: &str,
    definition: &CardDefinition,
    base: &ManaCost,
    x: u32,
    off: GenericOff,
) -> ManaCost {
    total_left_for_mana(state, player_id, definition, base, x, off, NO_LIFE_SYMBOLS)
}

/// CR 601.2f, 601.2g: the total cost and the payment of each symbol.
/// Without an explicit payment, the engine pays from the pool and pays
/// Phyrexian symbols with life when the pool has no mana for them.
pub(super) fn plan_payment(
    state: &GameState,
    player_id: &str,
    definition: &CardDefinition,
    payment: Payment,
    purpose: &SpendPurpose,
) -> Result<(ManaCost, Vec<SymbolPayment>), ActionError> {
    let Payment {
        base,
        x,
        explicit,
        reduced_for_targets,
        generic_off,
    } = payment;
    let pool = state
        .get_player(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .clone();
    let total_with_life = |life_symbols| {
        total_left_for_mana(
            state,
            player_id,
            definition,
            base,
            x,
            generic_off,
            life_symbols,
        )
    };
    if let Some(payments) = explicit {
        let payments = with_entries_for_zero_symbols(&total_with_life(NO_LIFE_SYMBOLS), payments);
        let life_symbols = life_paid_symbols(base, &payments);
        let total = total_with_life(life_symbols);
        // A payment made for the cost before the reduction for the targets
        // has too much mana on a generic symbol. The pool then pays the
        // reduced cost without a choice.
        if !reduced_for_targets || fits(&pool, &total, &payments, purpose) {
            return Ok((total, payments));
        }
    }
    let total = total_with_life(NO_LIFE_SYMBOLS);
    let payments = automatic_payment(&pool, &total, x, purpose)?;
    let life_symbols = life_paid_symbols(&total, &payments);
    if life_symbols == 0 {
        return Ok((total, payments));
    }
    let total = total_with_life(life_symbols);
    let payments = automatic_payment(&pool, &total, x, purpose)?;
    Ok((total, payments))
}

/// Whether `payments` has the right amount and types of mana for each
/// symbol of `total`. The pool can still hold too little of that mana.
fn fits(
    pool: &ManaPool,
    total: &ManaCost,
    payments: &[SymbolPayment],
    purpose: &SpendPurpose,
) -> bool {
    let (mana_cost, mana_payments) = without_life_paid_symbols(total, payments);
    !matches!(
        pool.clone()
            .try_pay_for(&mana_cost, &mana_payments, purpose),
        Err(PaymentError::WrongPaymentCount | PaymentError::InvalidPayment(_))
    )
}

/// CR 106.6: what the mana spent on a spell does to the spell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ManaRiders {
    pub(super) gains_haste: bool,
    pub(super) cant_be_countered: bool,
}

/// CR 601.2h: pays the mana, the life and the cards of the cost. Returns
/// what the mana spent does to the spell.
pub(super) fn pay_cost(
    state: &mut GameState,
    player_id: &str,
    total: &ManaCost,
    payments: &[SymbolPayment],
    purpose: &SpendPurpose,
    life: u32,
    objects: CostObjects,
) -> Result<ManaRiders, ActionError> {
    let (mana_cost, mana_payments) = without_life_paid_symbols(total, payments);
    let spent_restrictions = state
        .get_player_mut(player_id)
        .ok_or_else(|| ActionError::PlayerNotFound(player_id.to_string()))?
        .mana_pool
        .try_pay_for(&mana_cost, &mana_payments, purpose)
        .map_err(|error| ActionError::Illegal(error.to_string()))?;
    state.pay_life(player_id, life);
    for card in objects.exiled {
        state.move_object(card, ZoneType::Exile);
    }
    for permanent in objects.tapped {
        state.tap_permanent(permanent);
    }
    for permanent in objects.sacrificed {
        state.sacrifice(player_id, permanent);
    }
    // CR 701.9a, 614.1: a discarded card goes to the graveyard through
    // its replacement effects. A move that waits on a CR 616.1 choice is
    // asked once the spell is cast, before anyone gets priority.
    for card in objects.discarded {
        if state.is_in_hand(player_id, card) {
            state.send_to_graveyard(card);
        }
    }
    Ok(ManaRiders {
        gains_haste: spent_restrictions
            .iter()
            .any(|restriction| restriction.grants_haste(purpose)),
        cant_be_countered: spent_restrictions
            .iter()
            .any(|restriction| restriction.makes_uncounterable(purpose)),
    })
}

/// The total cost to cast the card that way with X as zero, for a list of
/// legal actions. `None` if the card cannot be cast that way.
pub(crate) fn cost_to_cast(
    state: &GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
) -> Option<ManaCost> {
    let definition = &state.objects.get(&object_id)?.definition;
    let mut base = if state.may_cast_free_from_exile(player_id, object_id) {
        ManaCost { symbols: vec![] }
    } else {
        match way {
            CastWay::Normal => definition.mana_cost.clone()?,
            CastWay::Alternative(index) => definition
                .casting
                .alternative_costs
                .get(index)?
                .mana
                .clone(),
        }
    };
    for cost in &definition.casting.additional_costs {
        if let (false, Some(mana)) = (cost.optional, &cost.mana) {
            base.symbols.extend(mana.symbols.iter().copied());
        }
    }
    Some(total_cost(state, player_id, definition, &base, 0, 0, 0))
}
