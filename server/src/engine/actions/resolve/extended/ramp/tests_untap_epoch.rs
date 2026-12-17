//! CR 400.7: Amulet of Vigor untaps the land that entered tapped. A land
//! that left the battlefield and came back is a new object, and the first
//! ability does not untap it.

use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::resolve::resolve_without_stack;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::game::card::ObjectId;
use crate::game::effect::Effect;
use crate::game::state::tests_helper::add_object;
use crate::game::state::{GameState, ResolutionContext};
use crate::game::zone::ZoneType;

const AMULET: &str = "Amulet of Vigor";
const LAND: &str = "Forest";
const TAPPED: bool = true;

/// The land enters tapped. Returns it and the effect of Amulet's trigger.
fn enter_tapped(state: &mut GameState) -> (ObjectId, Effect) {
    let amulet = on_battlefield(state, ALICE, registered(AMULET));
    let land = add_object(state, ALICE, registered(LAND));
    put_on_battlefield(state, land, TAPPED);
    let trigger = state
        .pending_triggers
        .iter()
        .find(|trigger| trigger.source_id == amulet)
        .expect("Amulet of Vigor triggers")
        .clone();
    state.pending_triggers.clear();
    (land, trigger.effect)
}

fn resolve_trigger(state: &mut GameState, effect: &Effect) {
    let context = ResolutionContext {
        controller: ALICE.into(),
        ..Default::default()
    };
    resolve_without_stack(state, effect, &context).unwrap();
}

fn is_tapped(state: &GameState, land: ObjectId) -> bool {
    state.objects[&land].tapped
}

#[test]
fn amulet_untaps_the_land_that_entered_tapped() {
    let mut state = main_phase_game();
    let (land, untap) = enter_tapped(&mut state);

    resolve_trigger(&mut state, &untap);

    assert!(!is_tapped(&state, land));
}

#[test]
fn amulet_leaves_a_land_that_left_and_came_back_tapped() {
    let mut state = main_phase_game();
    let (land, untap) = enter_tapped(&mut state);
    state.move_object(land, ZoneType::Hand);
    put_on_battlefield(&mut state, land, TAPPED);
    state.pending_triggers.clear();

    resolve_trigger(&mut state, &untap);

    assert!(is_tapped(&state, land));
}
