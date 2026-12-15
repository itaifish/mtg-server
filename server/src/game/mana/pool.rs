use serde::{Deserialize, Serialize};

use super::{ManaCost, ManaProduction, ManaRestriction, ManaSymbol, ManaType, SpendPurpose};

const ALL_MANA_TYPES: [ManaType; 6] = [
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
    ManaType::Colorless,
];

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
    fn total(&self) -> u32 {
        self.unrestricted
            + self
                .restricted
                .iter()
                .map(|restricted| restricted.amount)
                .sum::<u32>()
    }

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
        ALL_MANA_TYPES
            .iter()
            .all(|mana_type| self.slot(*mana_type).total() == 0)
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
