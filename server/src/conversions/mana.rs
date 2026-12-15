use mtg_server_sdk::model as api;

use crate::game::mana::{ManaPool, ManaPoolSlot, ManaType, SpendPurpose, SymbolPayment};

impl From<&api::ManaTypeEnum> for ManaType {
    fn from(mana_type: &api::ManaTypeEnum) -> Self {
        match mana_type {
            api::ManaTypeEnum::White => Self::White,
            api::ManaTypeEnum::Blue => Self::Blue,
            api::ManaTypeEnum::Black => Self::Black,
            api::ManaTypeEnum::Red => Self::Red,
            api::ManaTypeEnum::Green => Self::Green,
            api::ManaTypeEnum::Colorless => Self::Colorless,
        }
    }
}

impl From<&api::SymbolPaymentEntry> for SymbolPayment {
    fn from(entry: &api::SymbolPaymentEntry) -> Self {
        Self {
            paid_with: entry.paid_with.iter().map(Into::into).collect(),
        }
    }
}

impl From<&ManaPoolSlot> for api::ManaPoolSlotInfo {
    fn from(slot: &ManaPoolSlot) -> Self {
        Self {
            // CR 106.6: mana with an effect on what it is spent on, and no
            // limit, is listed with the mana that pays for anything.
            unrestricted: slot.available_for(&SpendPurpose::Other) as i32,
            restricted: slot
                .restricted
                .iter()
                .filter(|restricted| !restricted.restriction.allows(&SpendPurpose::Other))
                .map(|restricted| api::RestrictedManaInfo {
                    amount: restricted.amount as i32,
                    restriction: format!("{:?}", restricted.restriction),
                })
                .collect(),
        }
    }
}

impl From<&ManaPool> for api::ManaPoolInfo {
    fn from(pool: &ManaPool) -> Self {
        Self {
            white: (&pool.white).into(),
            blue: (&pool.blue).into(),
            black: (&pool.black).into(),
            red: (&pool.red).into(),
            green: (&pool.green).into(),
            colorless: (&pool.colorless).into(),
        }
    }
}
