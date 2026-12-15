use std::fmt;

use serde::{Deserialize, Serialize};

/// CR 105
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    White,
    Blue,
    Black,
    Red,
    Green,
}

impl Color {
    /// CR 105.1: the color's name, used by protection qualities.
    pub fn name(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Blue => "blue",
            Self::Black => "black",
            Self::Red => "red",
            Self::Green => "green",
        }
    }
}

/// CR 107.4a: the letter that stands for the color in a mana symbol.
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::White => "W",
            Self::Blue => "U",
            Self::Black => "B",
            Self::Red => "R",
            Self::Green => "G",
        })
    }
}

/// CR 107.4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaSymbol {
    /// CR 107.4a: {W}, {U}, {B}, {R}, {G}
    Colored(Color),
    /// CR 107.4b: {1}, {2}, etc. Generic mana, payable with any type.
    Generic(u32),
    /// CR 107.4c: {C} Colorless mana, payable only with colorless mana.
    Colorless,
    /// CR 107.4e: {W/U}, {B/R}, etc. Payable with either color.
    Hybrid(Color, Color),
    /// CR 107.4e: {2/W}, {2/B}, etc. Payable with one colored or two of any.
    MonocoloredHybrid(Color),
    /// CR 107.4e: {C/W}, {C/R}, etc. Payable with colorless or one colored.
    ColorlessHybrid(Color),
    /// CR 107.4f: {W/P}, {U/P}, etc. Payable with one colored mana or 2 life.
    Phyrexian(Color),
    /// CR 107.4f: {W/U/P}, {B/R/P}, etc. Payable with either color or 2 life.
    HybridPhyrexian(Color, Color),
    /// CR 107.4h: {S} Snow mana, payable with mana from a snow source.
    Snow,
    /// CR 107.3: {X} Variable mana.
    X,
}

/// CR 107.4: the symbol as printed, for example `{1}`, `{R}` or `{W/U}`.
impl fmt::Display for ManaSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colored(color) => write!(f, "{{{color}}}"),
            Self::Generic(amount) => write!(f, "{{{amount}}}"),
            Self::Colorless => f.write_str("{C}"),
            Self::Hybrid(a, b) => write!(f, "{{{a}/{b}}}"),
            Self::MonocoloredHybrid(color) => write!(f, "{{2/{color}}}"),
            Self::ColorlessHybrid(color) => write!(f, "{{C/{color}}}"),
            Self::Phyrexian(color) => write!(f, "{{{color}/P}}"),
            Self::HybridPhyrexian(a, b) => write!(f, "{{{a}/{b}/P}}"),
            Self::Snow => f.write_str("{S}"),
            Self::X => f.write_str("{X}"),
        }
    }
}

/// CR 202.1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaCost {
    pub symbols: Vec<ManaSymbol>,
}

impl ManaCost {
    /// CR 202.3
    pub fn mana_value(&self) -> u32 {
        self.symbols
            .iter()
            .map(|s| match s {
                ManaSymbol::Colored(_) => 1,
                ManaSymbol::Generic(n) => *n,
                ManaSymbol::Colorless => 1,
                ManaSymbol::Hybrid(_, _) => 1,
                // CR 202.3e: counts as the larger component.
                ManaSymbol::MonocoloredHybrid(_) => 2,
                ManaSymbol::ColorlessHybrid(_) => 1,
                ManaSymbol::Phyrexian(_) => 1,
                ManaSymbol::HybridPhyrexian(_, _) => 1,
                ManaSymbol::Snow => 1,
                // CR 107.3g: X is 0 when the object is not on the stack.
                ManaSymbol::X => 0,
            })
            .sum()
    }

    /// One CR 107.4 string per symbol, the form the API sends.
    pub fn symbol_strings(&self) -> Vec<String> {
        self.symbols.iter().map(ManaSymbol::to_string).collect()
    }
}

/// The whole cost as printed, for example `{1}{R}`.
impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.symbols.iter().try_for_each(|symbol| symbol.fmt(f))
    }
}

/// CR 106.1b
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaType {
    White,
    Blue,
    Black,
    Red,
    Green,
    Colorless,
}

impl From<Color> for ManaType {
    fn from(color: Color) -> Self {
        match color {
            Color::White => Self::White,
            Color::Blue => Self::Blue,
            Color::Black => Self::Black,
            Color::Red => Self::Red,
            Color::Green => Self::Green,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaProduction {
    pub mana_type: ManaType,
    pub amount: u32,
    /// `None` means unrestricted.
    pub restriction: Option<ManaRestriction>,
}

impl ManaProduction {
    pub fn new(mana_type: ManaType, amount: u32) -> Self {
        Self {
            mana_type,
            amount,
            restriction: None,
        }
    }
}

/// CR 106.6: a limit on how mana can be spent, or an effect on what the
/// mana is spent on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManaRestriction {
    /// e.g., Ancient Ziggurat: "spend this mana only to cast creature spells"
    CreatureSpell,
    /// Eldrazi Temple: "spend this mana only to cast colorless Eldrazi
    /// spells or activate abilities of colorless Eldrazi."
    EldraziSpellOrAbility,
    /// Arena of Glory: "If that mana is spent on a creature spell, it gains
    /// haste until end of turn." The mana can pay for anything.
    HasteForCreatureSpell,
}

/// CR 106.6: what mana is spent on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpendPurpose {
    /// A cost that no restriction names.
    Other,
    Spell {
        is_creature: bool,
        is_colorless_eldrazi: bool,
    },
    Ability {
        of_colorless_eldrazi: bool,
    },
}

impl ManaRestriction {
    /// Whether mana with this restriction can pay for `purpose`.
    pub fn allows(&self, purpose: &SpendPurpose) -> bool {
        match self {
            Self::HasteForCreatureSpell => true,
            _ => self.is_meant_for(purpose),
        }
    }

    /// CR 106.6: whether the mana gives haste to what it pays for.
    pub fn grants_haste(&self, purpose: &SpendPurpose) -> bool {
        *self == Self::HasteForCreatureSpell && self.is_meant_for(purpose)
    }

    /// Whether `purpose` is what the restriction names. Such mana is spent
    /// before unrestricted mana, which can pay for more.
    fn is_meant_for(&self, purpose: &SpendPurpose) -> bool {
        match (self, purpose) {
            (
                Self::CreatureSpell | Self::HasteForCreatureSpell,
                SpendPurpose::Spell { is_creature, .. },
            ) => *is_creature,
            (
                Self::EldraziSpellOrAbility,
                SpendPurpose::Spell {
                    is_colorless_eldrazi: is_eldrazi,
                    ..
                }
                | SpendPurpose::Ability {
                    of_colorless_eldrazi: is_eldrazi,
                },
            ) => *is_eldrazi,
            _ => false,
        }
    }
}

enum SpentMana {
    Unrestricted,
    Restricted(ManaRestriction),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RestrictedMana {
    pub amount: u32,
    pub restriction: ManaRestriction,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaPoolSlot {
    pub unrestricted: u32,
    pub restricted: Vec<RestrictedMana>,
}

impl ManaPoolSlot {
    /// CR 106.6: the mana in the slot that can pay for `purpose`.
    pub fn available_for(&self, purpose: &SpendPurpose) -> u32 {
        let restricted: u32 = self
            .restricted
            .iter()
            .filter(|restricted| restricted.restriction.allows(purpose))
            .map(|restricted| restricted.amount)
            .sum();
        self.unrestricted + restricted
    }
}

/// CR 106.4
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaPool {
    pub white: ManaPoolSlot,
    pub blue: ManaPoolSlot,
    pub black: ManaPoolSlot,
    pub red: ManaPoolSlot,
    pub green: ManaPoolSlot,
    pub colorless: ManaPoolSlot,
}

impl From<&[ManaProduction]> for ManaPool {
    fn from(productions: &[ManaProduction]) -> Self {
        let mut pool = Self::default();
        for p in productions {
            if let Some(ref restriction) = p.restriction {
                pool.add_restricted(p.mana_type, p.amount, restriction.clone());
            } else {
                pool.add(p.mana_type, p.amount);
            }
        }
        pool
    }
}

impl ManaPool {
    fn slot(&self, mana_type: ManaType) -> &ManaPoolSlot {
        match mana_type {
            ManaType::White => &self.white,
            ManaType::Blue => &self.blue,
            ManaType::Black => &self.black,
            ManaType::Red => &self.red,
            ManaType::Green => &self.green,
            ManaType::Colorless => &self.colorless,
        }
    }

    fn slot_mut(&mut self, mana_type: ManaType) -> &mut ManaPoolSlot {
        match mana_type {
            ManaType::White => &mut self.white,
            ManaType::Blue => &mut self.blue,
            ManaType::Black => &mut self.black,
            ManaType::Red => &mut self.red,
            ManaType::Green => &mut self.green,
            ManaType::Colorless => &mut self.colorless,
        }
    }

    /// TODO: replacement effects (e.g., Mana Reflection doubles mana)
    pub fn add(&mut self, mana_type: ManaType, amount: u32) {
        self.slot_mut(mana_type).unrestricted += amount;
    }

    pub fn add_restricted(
        &mut self,
        mana_type: ManaType,
        amount: u32,
        restriction: ManaRestriction,
    ) {
        let slot = self.slot_mut(mana_type);
        if let Some(entry) = slot
            .restricted
            .iter_mut()
            .find(|r| r.restriction == restriction)
        {
            entry.amount += amount;
        } else {
            slot.restricted.push(RestrictedMana {
                amount,
                restriction,
            });
        }
    }

    /// Spends unrestricted mana. Returns false and leaves the pool unchanged
    /// when the pool holds less than `amount`.
    pub fn spend(&mut self, mana_type: ManaType, amount: u32) -> bool {
        let slot = self.slot_mut(mana_type);
        if slot.unrestricted < amount {
            return false;
        }
        slot.unrestricted -= amount;
        true
    }

    /// Spends one mana. Restricted mana that is meant for `purpose` goes
    /// first, then unrestricted mana, then restricted mana that can pay for
    /// anything. `None` if no mana of the type can pay.
    fn spend_for(&mut self, mana_type: ManaType, purpose: &SpendPurpose) -> Option<SpentMana> {
        let slot = self.slot_mut(mana_type);
        let position = |slot: &ManaPoolSlot, wanted: &dyn Fn(&ManaRestriction) -> bool| {
            slot.restricted
                .iter()
                .position(|restricted| restricted.amount > 0 && wanted(&restricted.restriction))
        };
        let meant = position(slot, &|restriction| restriction.is_meant_for(purpose));
        let index = match meant {
            Some(index) => index,
            None if slot.unrestricted > 0 => {
                slot.unrestricted -= 1;
                return Some(SpentMana::Unrestricted);
            }
            None => position(slot, &|restriction| restriction.allows(purpose))?,
        };
        let restricted = &mut slot.restricted[index];
        restricted.amount -= 1;
        Some(SpentMana::Restricted(restricted.restriction.clone()))
    }

    /// The mana of this type that can pay for anything.
    pub fn available(&self, mana_type: ManaType) -> u32 {
        self.available_for(mana_type, &SpendPurpose::Other)
    }

    /// CR 106.6: the mana of this type that can pay for `purpose`.
    pub fn available_for(&self, mana_type: ManaType, purpose: &SpendPurpose) -> u32 {
        self.slot(mana_type).available_for(purpose)
    }

    /// CR 106.4: the pool empties at the end of each step and phase.
    /// TODO: replacement effects (e.g., Omnath keeps green mana)
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Pays `cost` with one `SymbolPayment` per symbol, in the order of the
    /// symbols. The pool is unchanged on failure. Mana with a restriction
    /// on how it is spent stays in the pool; use `try_pay_for` to name what
    /// the mana pays for.
    pub fn try_pay(
        &mut self,
        cost: &ManaCost,
        payments: &[SymbolPayment],
    ) -> Result<(), PaymentError> {
        self.try_pay_for(cost, payments, &SpendPurpose::Other)
            .map(|_| ())
    }

    /// CR 106.6: pays `cost` for `purpose`, with the restricted mana that
    /// can pay for it. Returns the restriction of each restricted mana that
    /// was spent. The pool is unchanged on failure.
    pub fn try_pay_for(
        &mut self,
        cost: &ManaCost,
        payments: &[SymbolPayment],
        purpose: &SpendPurpose,
    ) -> Result<Vec<ManaRestriction>, PaymentError> {
        if payments.len() != cost.symbols.len() {
            return Err(PaymentError::WrongPaymentCount);
        }

        for (symbol, payment) in cost.symbols.iter().zip(payments) {
            validate_payment(symbol, &payment.paid_with)?;
        }

        let snapshot = self.clone();
        let mut spent_restrictions = vec![];

        for payment in payments {
            for &mana_type in &payment.paid_with {
                match self.spend_for(mana_type, purpose) {
                    Some(SpentMana::Unrestricted) => {}
                    Some(SpentMana::Restricted(restriction)) => {
                        spent_restrictions.push(restriction);
                    }
                    None => {
                        *self = snapshot;
                        return Err(PaymentError::InsufficientMana);
                    }
                }
            }
        }

        Ok(spent_restrictions)
    }
}

/// The mana that pays for one symbol of a cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolPayment {
    /// Most symbols need exactly one mana. Generic `{N}` needs N. Monocolored
    /// hybrid `{2/W}` needs one mana of the color or two of any type.
    pub paid_with: Vec<ManaType>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PaymentError {
    #[error("wrong number of payments for cost symbols")]
    WrongPaymentCount,
    #[error("invalid payment for symbol: {0}")]
    InvalidPayment(String),
    #[error("not enough mana in pool")]
    InsufficientMana,
}

/// CR 107.4e: the generic half of a monocolored hybrid symbol such as `{2/W}`.
const MONOCOLORED_HYBRID_GENERIC_COST: usize = 2;

fn validate_payment(symbol: &ManaSymbol, paid_with: &[ManaType]) -> Result<(), PaymentError> {
    match symbol {
        ManaSymbol::Colored(color) => {
            let expected: ManaType = (*color).into();
            if paid_with != [expected] {
                return Err(PaymentError::InvalidPayment(format!(
                    "colored symbol requires exactly one {:?} mana",
                    color
                )));
            }
        }
        ManaSymbol::Generic(n) => {
            if paid_with.len() != *n as usize {
                return Err(PaymentError::InvalidPayment(format!(
                    "generic({}) requires exactly {} mana of any type",
                    n, n
                )));
            }
        }
        ManaSymbol::Colorless => {
            if paid_with != [ManaType::Colorless] {
                return Err(PaymentError::InvalidPayment(
                    "colorless symbol requires exactly one colorless mana".into(),
                ));
            }
        }
        ManaSymbol::Hybrid(a, b) => {
            let ma: ManaType = (*a).into();
            let mb: ManaType = (*b).into();
            if paid_with != [ma] && paid_with != [mb] {
                return Err(PaymentError::InvalidPayment(format!(
                    "hybrid symbol requires one {:?} or one {:?}",
                    a, b
                )));
            }
        }
        ManaSymbol::MonocoloredHybrid(color) => {
            let mc: ManaType = (*color).into();
            if paid_with != [mc] && paid_with.len() != MONOCOLORED_HYBRID_GENERIC_COST {
                return Err(PaymentError::InvalidPayment(format!(
                    "monocolored hybrid requires one {:?} or two of any",
                    color
                )));
            }
        }
        ManaSymbol::Phyrexian(color) => {
            // TODO: allow paying 2 life instead
            let mc: ManaType = (*color).into();
            if paid_with != [mc] {
                return Err(PaymentError::InvalidPayment(
                    "phyrexian symbol requires one colored mana (life payment not yet supported)"
                        .into(),
                ));
            }
        }
        // CR 107.3: any amount of any mana pays for X.
        ManaSymbol::X => {}
        _ => {
            return Err(PaymentError::InvalidPayment(
                "unsupported mana symbol type".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_display;
#[cfg(test)]
mod tests_purpose;
