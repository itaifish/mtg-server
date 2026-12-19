use super::tests_support::{
    cast_and_resolve, chosen, creature, graveyard, main_phase_game, on_battlefield, ALICE,
};
use crate::engine::state_based;
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::{Effect, TargetKind};
use crate::game::keyword::Keyword;
use crate::game::stack::SpellTarget;
use crate::game::zone::ZoneType;

const FIRST: usize = 0;

fn destroy_target() -> Effect {
    Effect::Destroy {
        target: chosen(FIRST, TargetKind::Creature),
    }
}

// CR 701.19a
#[test]
fn a_shield_replaces_one_destruction_and_taps_the_creature() {
    let mut state = main_phase_game();
    let bear = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.add_regeneration_shield(bear);

    cast_and_resolve(
        &mut state,
        destroy_target(),
        vec![SpellTarget::Object(bear)],
    )
    .unwrap();
    assert!(state.battlefield.contains(&bear));
    assert!(state.objects[&bear].tapped);

    cast_and_resolve(
        &mut state,
        destroy_target(),
        vec![SpellTarget::Object(bear)],
    )
    .unwrap();
    assert!(graveyard(&state, ALICE).contains(&bear));
}

// CR 704.5g: lethal damage destroys, so a shield saves the creature and
// removes the damage.
#[test]
fn a_shield_saves_a_creature_from_lethal_damage() {
    let mut state = main_phase_game();
    let bear = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.add_regeneration_shield(bear);
    state.objects.get_mut(&bear).unwrap().damage_marked = 2;

    state_based::check(&mut state);

    assert!(state.battlefield.contains(&bear));
    assert_eq!(state.objects[&bear].damage_marked, 0);
}

// CR 702.12b: an indestructible permanent is not destroyed, so it keeps
// its shield.
#[test]
fn an_indestructible_permanent_keeps_its_shield() {
    let mut state = main_phase_game();
    let bear = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.add_continuous_effect(ContinuousEffect::new(
        bear,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bear),
        Modification::AddKeyword(Keyword::Indestructible),
    ));
    state.add_regeneration_shield(bear);

    assert!(!state.destroy(bear));

    assert!(!state.objects[&bear].tapped);
    assert!(state.use_regeneration_shield(bear));
}

// CR 400.7: a shield belongs to the permanent as it was, not to the card
// that comes back.
#[test]
fn a_shield_does_not_follow_a_permanent_that_left_and_came_back() {
    let mut state = main_phase_game();
    let bear = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.add_regeneration_shield(bear);
    state.move_object(bear, ZoneType::Exile);
    state.move_object(bear, ZoneType::Battlefield);

    assert!(state.destroy(bear));
}
