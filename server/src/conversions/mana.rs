use mtg_engine::game::mana::{
    ManaPool, ManaPoolSlot, ManaRestriction, ManaType, SpendPurpose, SymbolPayment,
};
use mtg_server_sdk::model as api;

use crate::conversions::{Convert, ConvertInto};

/// The names the API gives restrictions. The frontend reads these to tell
/// which costs the restricted mana can pay.
const CREATURE_SPELL: &str = "CreatureSpell";
const ELDRAZI_SPELL_OR_ABILITY: &str = "EldraziSpellOrAbility";
const HASTE_FOR_CREATURE_SPELL: &str = "HasteForCreatureSpell";
const LEGENDARY_SPELL: &str = "LegendarySpell";
const LAND_ABILITY: &str = "LandAbility";
const CREATURE_OF_CHOSEN_TYPE: &str = "CreatureOfChosenType";

fn restriction_name(restriction: &ManaRestriction) -> &'static str {
    match restriction {
        ManaRestriction::CreatureSpell => CREATURE_SPELL,
        ManaRestriction::EldraziSpellOrAbility => ELDRAZI_SPELL_OR_ABILITY,
        ManaRestriction::HasteForCreatureSpell => HASTE_FOR_CREATURE_SPELL,
        ManaRestriction::LegendarySpell => LEGENDARY_SPELL,
        ManaRestriction::LandAbility => LAND_ABILITY,
        ManaRestriction::CreatureOfChosenType { .. } => CREATURE_OF_CHOSEN_TYPE,
    }
}

impl Convert<&api::ManaTypeEnum> for ManaType {
    fn convert(mana_type: &api::ManaTypeEnum) -> Self {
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

impl Convert<&api::SymbolPaymentEntry> for SymbolPayment {
    fn convert(entry: &api::SymbolPaymentEntry) -> Self {
        Self {
            paid_with: entry
                .paid_with
                .iter()
                .map(ConvertInto::convert_into)
                .collect(),
        }
    }
}

impl Convert<&ManaPoolSlot> for api::ManaPoolSlotInfo {
    fn convert(slot: &ManaPoolSlot) -> Self {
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
                    restriction: restriction_name(&restricted.restriction).to_string(),
                })
                .collect(),
        }
    }
}

impl Convert<&ManaPool> for api::ManaPoolInfo {
    fn convert(pool: &ManaPool) -> Self {
        Self {
            white: (&pool.white).convert_into(),
            blue: (&pool.blue).convert_into(),
            black: (&pool.black).convert_into(),
            red: (&pool.red).convert_into(),
            green: (&pool.green).convert_into(),
            colorless: (&pool.colorless).convert_into(),
        }
    }
}
