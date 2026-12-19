use std::collections::HashMap;

use mtg_engine::cards::card_by_name;
use mtg_engine::game::ability::{Abilities, AbilityCost, ActivatedAbility};
use mtg_engine::game::card::{CardDefinition, CardType, ObjectId};
use mtg_engine::game::mana::ManaType;
use mtg_engine::game::state::tests_helper::add_object;
use mtg_engine::game::state::GameState;
use mtg_engine::game::zone::ZoneType;

pub const ALICE: &str = "alice";
pub const BOB: &str = "bob";

pub const LIFE_PAYMENT: u32 = 1;

/// Puts a registered card on the battlefield under its owner's control.
pub fn add_permanent(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let definition = card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone();
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// A land with two mana abilities. The first costs life, which the engine
/// cannot pay yet, so only the second one is legal.
pub fn add_land_with_unpayable_first_ability(state: &mut GameState, owner: &str) -> ObjectId {
    let unpayable = ActivatedAbility {
        costs: vec![AbilityCost::TapSelf, AbilityCost::PayLife(LIFE_PAYMENT)],
        ..ActivatedAbility::tap_for(ManaType::Black)
    };
    let definition = CardDefinition {
        name: "Test Pain Land".into(),
        card_types: vec![CardType::Land],
        abilities: Abilities {
            activated: HashMap::from([(
                ZoneType::Battlefield,
                vec![unpayable, ActivatedAbility::tap_for(ManaType::Red)],
            )]),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}
