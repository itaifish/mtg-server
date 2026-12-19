use crate::engine::actions::legality::illegal;
use crate::engine::actions::ActionError;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::CastWay;
use crate::game::effect::extended::ExtendedValue;
use crate::game::effect::Value;
use crate::game::mana::{
    Color, ManaCost, ManaPool, ManaSymbol, ManaType, SpendPurpose, SymbolPayment,
};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

use super::payment::{base_cost, ChosenCosts};
use super::reduce_for_targets;

pub(crate) const UNEQUAL_X: &str = "every {X} in a cost takes the same amount of mana";
pub(crate) const NOT_ENOUGH_MANA: &str = "not enough mana in the pool to pay the cost";
pub(crate) const X_NOT_PAID: &str = "the mana paid for {X} does not match the announced X";
const SNOW_PAYMENT: &str = "paying {S} from the mana pool without a choice";
const NO_MANA: ManaSymbol = ManaSymbol::Generic(0);

/// CR 107.4f: the life that pays for one Phyrexian mana symbol.
pub(super) const PHYREXIAN_LIFE: u32 = 2;
/// CR 107.4e: the generic half of a monocolored hybrid symbol such as `{2/W}`.
const MONOCOLORED_HYBRID_GENERIC: u32 = 2;

/// The order in which mana of any type pays for generic costs: colorless
/// first, so colored mana stays for colored costs.
const MANA_TYPES: [ManaType; 6] = [
    ManaType::Colorless,
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
];

const MANA_COLORS: [(ManaType, Color); 5] = [
    (ManaType::White, Color::White),
    (ManaType::Blue, Color::Blue),
    (ManaType::Black, Color::Black),
    (ManaType::Red, Color::Red),
    (ManaType::Green, Color::Green),
];

/// CR 601.2b: the X the caster announced, or `None` when the caster must
/// still be asked for it.
///
/// `declared` is the X sent with the action. With a payment, the mana on
/// each {X} must match it. Without `declared`, X is the mana paid for {X},
/// and a payment with no mana on any {X} has not announced X, so the caster
/// is asked rather than casting with X=0.
pub(super) fn announced_x(
    cost: &ManaCost,
    payment: Option<&[SymbolPayment]>,
    declared: Option<u32>,
) -> Result<Option<u32>, ActionError> {
    let Some(payment) = payment else {
        return Ok(declared);
    };
    let paid = mana_on_x(cost, payment)?;
    match declared {
        Some(x) if paid.is_some_and(|paid| paid != x) => Err(illegal(X_NOT_PAID)),
        Some(x) => Ok(Some(x)),
        None => Ok(paid.filter(|&x| x > 0)),
    }
}

/// CR 107.3a: the mana paid for each {X} in the cost, or `None` when the
/// cost has no {X}.
fn mana_on_x(cost: &ManaCost, payment: &[SymbolPayment]) -> Result<Option<u32>, ActionError> {
    let paid_for_x: Vec<usize> = cost
        .symbols
        .iter()
        .zip(payment)
        .filter(|(symbol, _)| **symbol == ManaSymbol::X)
        .map(|(_, payment)| payment.paid_with.len())
        .collect();
    let Some(&x) = paid_for_x.first() else {
        return Ok(None);
    };
    if paid_for_x.iter().any(|&other| other != x) {
        return Err(illegal(UNEQUAL_X));
    }
    Ok(Some(u32::try_from(x).unwrap_or(u32::MAX)))
}

/// CR 601.2f: the total cost of a spell. It starts from `base`, the mana
/// cost or alternative cost plus the additional costs, then applies the
/// cost increases, then the reductions, then a cost floor such as
/// Trinisphere's.
///
/// The symbols of `base` keep their places, so a payment lines up with the
/// printed cost: an increase joins the first generic symbol or goes last,
/// and a reduction can leave a `{0}`.
///
/// `life_symbols` is how many Phyrexian symbols are paid with life. The
/// floor counts mana only, so life in place of mana raises what it adds.
///
/// `chosen_reduction` is a reduction that depends on a choice made as the
/// spell is cast, such as March of Otherworldly Light's "{2} less for each
/// white card exiled". It can take mana off {X}.
pub(crate) fn total_cost(
    state: &GameState,
    caster: &str,
    definition: &CardDefinition,
    base: &ManaCost,
    x: u32,
    life_symbols: u32,
    chosen_reduction: u32,
) -> ManaCost {
    let changes = state.spell_cost_changes_for_card(caster, definition);
    let own_reduction = definition
        .casting
        .generic_reduction
        .as_ref()
        .map_or(0, |value| cast_time_value(state, caster, value));

    let mut cost = base.clone();
    add_generic(&mut cost, changes.increase);
    if chosen_reduction > 0 {
        x_as_generic(&mut cost, x);
    }
    reduce_generic(
        &mut cost,
        changes.reduction + own_reduction + chosen_reduction,
    );

    if let Some(floor) = changes.floor {
        let mana = mana_amount(&cost, x).saturating_sub(life_symbols);
        add_generic(&mut cost, floor.saturating_sub(mana));
    }
    cost
}

impl GameState {
    /// CR 601.2f: the total cost, with X as zero, to cast the card that way
    /// with `targets`, for a list of legal actions. "This spell costs {N}
    /// less to cast if it targets ..." applies when one of the targets
    /// matches. `None` if the card cannot be cast that way.
    pub(crate) fn cost_to_cast_at(
        &self,
        player_id: &str,
        object_id: ObjectId,
        way: CastWay,
        targets: &[SpellTarget],
    ) -> Option<ManaCost> {
        let definition = &self.objects.get(&object_id)?.definition;
        let costs = ChosenCosts::new(&definition.casting, way, &[]);
        let mut base = base_cost(self, player_id, definition, object_id, &costs, &[]).ok()?;
        reduce_for_targets(self, definition, &mut base, targets);
        Some(total_cost(self, player_id, definition, &base, 0, 0, 0))
    }
}

fn cast_time_value(state: &GameState, caster: &str, value: &Value) -> u32 {
    match value {
        Value::Constant(amount) => *amount,
        Value::Count(selector) => state.select(selector, caster).map_or(0, |matched| {
            u32::try_from(matched.len()).unwrap_or(u32::MAX)
        }),
        Value::Extended(ExtendedValue::Domain) => state.domain_count(caster),
        Value::Extended(ExtendedValue::OpponentsWhoLostLifeThisTurn) => {
            state.opponents_who_lost_life_this_turn(caster)
        }
        Value::Extended(ExtendedValue::NoncombatDamageToOpponentsThisTurn) => {
            state.noncombat_damage_to_opponents_this_turn(caster)
        }
        Value::Extended(ExtendedValue::Times { factor, value }) => {
            factor.saturating_mul(cast_time_value(state, caster, value))
        }
        Value::X | Value::Extended(_) => 0,
    }
}

fn add_generic(cost: &mut ManaCost, amount: u32) {
    if amount == 0 {
        return;
    }
    let first_generic = cost.symbols.iter_mut().find_map(|symbol| match symbol {
        ManaSymbol::Generic(generic) => Some(generic),
        _ => None,
    });
    match first_generic {
        Some(generic) => *generic += amount,
        None => cost.symbols.push(ManaSymbol::Generic(amount)),
    }
}

/// CR 107.3, 601.2f: the value of X is generic mana of the total cost, so a
/// reduction or a payment of generic mana can take it off X too.
pub(super) fn x_as_generic(cost: &mut ManaCost, x: u32) {
    for symbol in &mut cost.symbols {
        if *symbol == ManaSymbol::X {
            *symbol = ManaSymbol::Generic(x);
        }
    }
}

/// CR 118.7c: a reduction of generic mana lowers only the generic part.
pub(super) fn reduce_generic(cost: &mut ManaCost, amount: u32) {
    let mut remaining = amount;
    for symbol in &mut cost.symbols {
        if let ManaSymbol::Generic(generic) = symbol {
            let reduced = remaining.min(*generic);
            *generic -= reduced;
            remaining -= reduced;
        }
    }
}

/// The generic mana in `cost`, with each {X} as `x`.
pub(super) fn generic_mana(cost: &ManaCost, x: u32) -> u32 {
    cost.symbols
        .iter()
        .map(|symbol| match symbol {
            ManaSymbol::Generic(amount) => *amount,
            ManaSymbol::X => x,
            _ => 0,
        })
        .sum()
}

/// CR 601.2h: the mana in `payments`.
pub(super) fn mana_spent(payments: &[SymbolPayment]) -> u32 {
    let spent: usize = payments.iter().map(|payment| payment.paid_with.len()).sum();
    u32::try_from(spent).unwrap_or(u32::MAX)
}

/// The mana that pays `cost` when every symbol is paid with mana.
pub(super) fn mana_amount(cost: &ManaCost, x: u32) -> u32 {
    cost.symbols
        .iter()
        .map(|symbol| match symbol {
            ManaSymbol::Generic(amount) => *amount,
            ManaSymbol::X => x,
            _ => 1,
        })
        .sum()
}

fn is_phyrexian(symbol: &ManaSymbol) -> bool {
    matches!(
        symbol,
        ManaSymbol::Phyrexian(_) | ManaSymbol::HybridPhyrexian(_, _)
    )
}

/// CR 107.4f: the Phyrexian symbols that `payments` pays with life, which
/// are the ones with no mana.
pub(super) fn life_paid_symbols(cost: &ManaCost, payments: &[SymbolPayment]) -> u32 {
    let count = cost
        .symbols
        .iter()
        .zip(payments)
        .filter(|(symbol, payment)| is_phyrexian(symbol) && payment.paid_with.is_empty())
        .count();
    u32::try_from(count).unwrap_or(u32::MAX)
}

/// CR 118.7: a payment for the cost as the legal actions list it has no
/// entry for a `{0}` that a reduction left next to other symbols. Such a
/// payment gets an empty entry for each `{0}` of `total`, so that each
/// entry lines up with its symbol. Any other payment stays as it is.
pub(super) fn with_entries_for_zero_symbols(
    total: &ManaCost,
    payments: Vec<SymbolPayment>,
) -> Vec<SymbolPayment> {
    let zeros = total
        .symbols
        .iter()
        .filter(|symbol| **symbol == NO_MANA)
        .count();
    if zeros == 0 || payments.len() + zeros != total.symbols.len() {
        return payments;
    }
    let mut given = payments.into_iter();
    total
        .symbols
        .iter()
        .map(|symbol| {
            if *symbol == NO_MANA {
                SymbolPayment { paid_with: vec![] }
            } else {
                given.next().unwrap_or(SymbolPayment { paid_with: vec![] })
            }
        })
        .collect()
}

/// The cost and the payments without the Phyrexian symbols that life pays
/// for, so the mana pool checks only the mana.
pub(super) fn without_life_paid_symbols(
    cost: &ManaCost,
    payments: &[SymbolPayment],
) -> (ManaCost, Vec<SymbolPayment>) {
    if cost.symbols.len() != payments.len() {
        return (cost.clone(), payments.to_vec());
    }
    let (symbols, payments) = cost
        .symbols
        .iter()
        .zip(payments)
        .filter(|(symbol, payment)| !(is_phyrexian(symbol) && payment.paid_with.is_empty()))
        .map(|(symbol, payment)| (*symbol, payment.clone()))
        .unzip();
    (ManaCost { symbols }, payments)
}

/// CR 702.146a: the colors of the mana in `payments`.
pub(super) fn colors_spent(payments: &[SymbolPayment]) -> Vec<Color> {
    MANA_COLORS
        .iter()
        .filter(|(mana_type, _)| {
            payments
                .iter()
                .any(|payment| payment.paid_with.contains(mana_type))
        })
        .map(|(_, color)| *color)
        .collect()
}

/// CR 601.2h: the color of each colored mana in `payments`, one entry for
/// each mana.
pub(super) fn colored_mana_spent(payments: &[SymbolPayment]) -> Vec<Color> {
    payments
        .iter()
        .flat_map(|payment| &payment.paid_with)
        .filter_map(|mana_type| {
            MANA_COLORS
                .iter()
                .find(|(colored, _)| colored == mana_type)
                .map(|(_, color)| *color)
        })
        .collect()
}

/// CR 106.6: the mana in the pool that can pay for `purpose`.
pub(super) fn pool_total(pool: &ManaPool, purpose: &SpendPurpose) -> u32 {
    MANA_TYPES
        .iter()
        .map(|mana_type| pool.available_for(*mana_type, purpose))
        .sum()
}

/// The mana of each type that is left while a cost is paid.
struct Remaining([u32; MANA_TYPES.len()]);

impl Remaining {
    fn of(pool: &ManaPool, purpose: &SpendPurpose) -> Self {
        Self(MANA_TYPES.map(|mana_type| pool.available_for(mana_type, purpose)))
    }

    fn take(&mut self, mana_type: ManaType) -> Option<ManaType> {
        let index = MANA_TYPES
            .iter()
            .position(|candidate| *candidate == mana_type)?;
        let amount = self.0.get_mut(index).filter(|amount| **amount > 0)?;
        *amount -= 1;
        Some(mana_type)
    }

    fn take_color(&mut self, color: Color) -> Option<ManaType> {
        self.take(color.into())
    }

    /// Colorless mana first, then the type with the most mana left.
    fn take_any(&mut self) -> Option<ManaType> {
        self.take(ManaType::Colorless).or_else(|| {
            let richest = MANA_TYPES
                .iter()
                .zip(self.0)
                .max_by_key(|(_, amount)| *amount)
                .map(|(mana_type, _)| *mana_type)?;
            self.take(richest)
        })
    }

    fn take_many(&mut self, count: u32) -> Option<Vec<ManaType>> {
        (0..count).map(|_| self.take_any()).collect()
    }
}

/// CR 601.2h: pays `cost` from the mana in the pool that can pay for
/// `purpose`, without a choice by the player. Each symbol that names a type of mana is paid
/// first, then the generic symbols and X. A Phyrexian symbol with no mana of
/// its color is paid with life, as an empty payment.
pub(crate) fn automatic_payment(
    pool: &ManaPool,
    cost: &ManaCost,
    x: u32,
    purpose: &SpendPurpose,
) -> Result<Vec<SymbolPayment>, ActionError> {
    let mut remaining = Remaining::of(pool, purpose);
    let mut payments: Vec<Option<Vec<ManaType>>> = vec![None; cost.symbols.len()];

    for (symbol, payment) in cost.symbols.iter().zip(&mut payments) {
        let paid = match symbol {
            ManaSymbol::Colored(color) => remaining.take_color(*color),
            ManaSymbol::Colorless => remaining.take(ManaType::Colorless),
            ManaSymbol::Hybrid(first, second) => remaining
                .take_color(*first)
                .or_else(|| remaining.take_color(*second)),
            ManaSymbol::ColorlessHybrid(color) => remaining
                .take(ManaType::Colorless)
                .or_else(|| remaining.take_color(*color)),
            ManaSymbol::Phyrexian(color) => {
                *payment = Some(remaining.take_color(*color).into_iter().collect());
                continue;
            }
            ManaSymbol::HybridPhyrexian(first, second) => {
                let mana = remaining
                    .take_color(*first)
                    .or_else(|| remaining.take_color(*second));
                *payment = Some(mana.into_iter().collect());
                continue;
            }
            ManaSymbol::MonocoloredHybrid(color) => match remaining.take_color(*color) {
                Some(mana) => Some(mana),
                None => continue,
            },
            ManaSymbol::Snow => return Err(ActionError::Unimplemented(SNOW_PAYMENT.into())),
            ManaSymbol::Generic(_) | ManaSymbol::X => continue,
        };
        *payment = Some(vec![paid.ok_or_else(|| illegal(NOT_ENOUGH_MANA))?]);
    }

    for (symbol, payment) in cost.symbols.iter().zip(&mut payments) {
        if payment.is_some() {
            continue;
        }
        let count = match symbol {
            ManaSymbol::Generic(amount) => *amount,
            ManaSymbol::X => x,
            _ => MONOCOLORED_HYBRID_GENERIC,
        };
        *payment = Some(
            remaining
                .take_many(count)
                .ok_or_else(|| illegal(NOT_ENOUGH_MANA))?,
        );
    }

    Ok(payments
        .into_iter()
        .map(|paid_with| SymbolPayment {
            paid_with: paid_with.unwrap_or_default(),
        })
        .collect())
}
