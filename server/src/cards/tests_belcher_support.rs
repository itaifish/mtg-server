use super::tests_affinity_support::paid;
use super::tests_support::{add_mana, ALICE};
use crate::engine::actions::activate_ability;
use crate::game::card::ObjectId;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

pub(super) const BELCHER: &str = "Goblin Charbelcher";
pub(super) const BLOOM: &str = "Lotus Bloom";
pub(super) const TAMESHI: &str = "Tameshi, Reality Architect";
pub(super) const SPECIMEN: &str = "Hydroelectric Specimen";
pub(super) const TRAINER: &str = "Thundertrap Trainer";
pub(super) const BEARS: &str = "Grizzly Bears";
pub(super) const BOLT: &str = "Lightning Bolt";
pub(super) const MOUNTAIN: &str = "Mountain";
pub(super) const ISLAND: &str = "Island";
pub(super) const STARTING_LIFE: i32 = 20;
const BELCH: usize = 0;
const BELCH_MANA: u32 = 3;

pub(super) fn belch(state: &mut GameState, belcher: ObjectId, target: SpellTarget) {
    add_mana(state, ALICE, ManaType::Colorless, BELCH_MANA);
    activate_ability(
        state,
        ALICE,
        belcher,
        BELCH,
        vec![target],
        &[paid(ManaType::Colorless, BELCH_MANA)],
    )
    .unwrap();
}

pub(super) fn payments(symbols: &[(ManaType, u32)]) -> Vec<SymbolPayment> {
    symbols
        .iter()
        .map(|(mana, amount)| paid(*mana, *amount))
        .collect()
}
