use super::spells::CHARGE;
use super::tests_support::{attack_bob, in_library, permanent, resolve, ALICE, BOB};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::combat::declare_blockers;
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

pub(super) const DASH: CastWay = CastWay::Alternative(0);
pub(super) const STARTING_LIFE: i32 = 20;
pub(super) const KARN_PLUS_ONE: usize = 0;
pub(super) const UGIN_MINUS_ELEVEN: usize = 2;
pub(super) const PYROMANCER_GRAVEYARD_ABILITY: usize = 0;
pub(super) const BOMBARDMENT: usize = 0;
pub(super) const LIQUIMETAL: usize = 0;
pub(super) const FIRST_MANA_ABILITY: usize = 0;
pub(super) const BOLT_DAMAGE: u32 = 3;
pub(super) const TREASURE_RED: usize = 3;
pub(super) const ESCAPE_EXILED_CARDS: u32 = 2;

pub(super) fn charge() -> CounterType {
    CounterType::Named(CHARGE.into())
}

pub(super) fn payment(mana: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }]
}

/// A Chalice of the Void that is already on the battlefield with `counters`
/// charge counters.
pub(super) fn chalice(state: &mut GameState, controller: &str, counters: u32) -> ObjectId {
    let id = permanent(state, controller, "Chalice of the Void");
    state
        .objects
        .get_mut(&id)
        .unwrap()
        .add_counters(charge(), counters);
    id
}

pub(super) fn in_zone(state: &GameState, object_id: ObjectId) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

pub(super) fn cast_way(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    way: CastWay,
) -> Result<(), crate::engine::actions::ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            way: Some(way),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
}

pub(super) fn cast_cost(state: &GameState, player_id: &str, object_id: ObjectId) -> Vec<String> {
    for_player(state, player_id)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id: id,
                mana_cost,
                ..
            } if id == object_id => Some(mana_cost.symbol_strings()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("object {object_id} has no cast action"))
}

/// Ragavan, already on the battlefield, hits Bob and exiles the top card of
/// his library. Returns Ragavan and the exiled card.
pub(super) fn ragavan_steals(state: &mut GameState, top: &str) -> (ObjectId, ObjectId) {
    let stolen = in_library(state, BOB, &["Plains", top])[1];
    let ragavan = permanent(state, ALICE, "Ragavan, Nimble Pilferer");
    attack_bob(state, &[ragavan]);
    resolve(state);
    declare_blockers(state, BOB, vec![]).unwrap();
    resolve(state);
    resolve(state);
    assert!(state.exile.contains(&stolen));
    (ragavan, stolen)
}
