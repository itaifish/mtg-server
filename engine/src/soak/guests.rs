//! No card of the frozen lists has evoke or escape. These two cards bring
//! both into the soak.

use std::collections::HashMap;

use rand::seq::SliceRandom;

use crate::game::ability::{Abilities, TriggeredAbility};
use crate::game::card::{CardDefinition, CardInstance, CardType};
use crate::game::casting::{AlternativeCost, CastingRules};
use crate::game::effect::{Effect, PlayerSpec, Value};
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

pub(crate) const EVOKER: &str = "Soak Evoker";
pub(crate) const ESCAPEE: &str = "Soak Escapee";
pub(crate) const GUESTS: [&str; 2] = [EVOKER, ESCAPEE];
/// Copies of each guest card in a deck that holds them.
pub(crate) const GUEST_COPIES: usize = 3;

const EVOKER_COST: u32 = 4;
const EVOKE_COST: u32 = 1;
const EVOKER_SIZE: i32 = 3;
const EVOKER_LIFE: u32 = 2;
const ESCAPEE_COST: u32 = 2;
const ESCAPE_COST: u32 = 2;
const ESCAPE_EXILED_CARDS: u32 = 2;
const ESCAPEE_SIZE: i32 = 2;

fn generic(amount: u32) -> ManaCost {
    ManaCost {
        symbols: vec![ManaSymbol::Generic(amount)],
    }
}

fn creature(name: &str, cost: u32, size: i32, alternative: AlternativeCost) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        mana_cost: Some(generic(cost)),
        card_types: vec![CardType::Creature],
        power: Some(size),
        toughness: Some(size),
        casting: CastingRules {
            alternative_costs: vec![alternative],
            ..Default::default()
        },
        ..Default::default()
    }
}

/// {4} 3/3 with evoke {1} and "When this creature enters, you gain 2 life."
pub(crate) fn evoker() -> CardDefinition {
    let enters = TriggeredAbility {
        trigger: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::IsSelf],
        effect: Effect::GainLife {
            amount: Value::Constant(EVOKER_LIFE),
            player: PlayerSpec::Controller,
        },
        needs_targets: false,
        target_optional: false,
        description: "When this creature enters, you gain 2 life.".into(),
    };
    CardDefinition {
        abilities: Abilities {
            triggered: HashMap::from([(ZoneType::Battlefield, vec![enters])]),
            ..Default::default()
        },
        ..creature(
            EVOKER,
            EVOKER_COST,
            EVOKER_SIZE,
            AlternativeCost::evoke(generic(EVOKE_COST)),
        )
    }
}

/// {2} 2/2 with escape: {2}, exile two other cards from your graveyard.
pub(crate) fn escapee() -> CardDefinition {
    creature(
        ESCAPEE,
        ESCAPEE_COST,
        ESCAPEE_SIZE,
        AlternativeCost::escape(generic(ESCAPE_COST), ESCAPE_EXILED_CARDS),
    )
}

/// Shuffles `GUEST_COPIES` of each guest card into the player's library.
pub(crate) fn add_guests(state: &mut GameState, player_id: &str) {
    for definition in [evoker(), escapee()] {
        for _ in 0..GUEST_COPIES {
            let id = state.new_object_id();
            let card = CardInstance::new(id, player_id, definition.clone());
            state.objects.insert(id, card);
            if let Some(zones) = state.player_zones.get_mut(player_id) {
                zones.library.push(id);
            }
        }
    }
    if let Some(zones) = state.player_zones.get_mut(player_id) {
        zones.library.shuffle(&mut state.rng);
    }
}
