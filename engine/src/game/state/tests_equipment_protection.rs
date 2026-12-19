use super::attachments::EQUIPMENT_SUBTYPE;
use super::tests_helper::{add_creature, add_object, two_player_game};
use super::GameState;
use crate::engine::state_based;
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;

const ALICE: &str = "alice";

fn red_equipment(state: &mut GameState) -> ObjectId {
    let definition = CardDefinition {
        name: "Red Test Equipment".into(),
        card_types: vec![CardType::Artifact],
        subtypes: vec![EQUIPMENT_SUBTYPE.into()],
        colors: vec![Color::Red],
        ..Default::default()
    };
    let id = add_object(state, ALICE, definition);
    state.battlefield.insert(id);
    id
}

fn give_protection(state: &mut GameState, creature: ObjectId, color: Color) {
    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(creature),
        Modification::AddKeyword(Keyword::Protection(color.name().to_string())),
    ));
}

// CR 702.16d: a creature with protection from red can't be equipped by red
// Equipment.
#[test]
fn red_equipment_cannot_equip_a_creature_with_protection_from_red() {
    let mut state = two_player_game();
    let equipment = red_equipment(&mut state);
    let creature = add_creature(&mut state, ALICE, 2, 2);
    give_protection(&mut state, creature, Color::Red);

    state.attach(equipment, creature);

    assert_eq!(state.equipped_creature(equipment), None);
}

// CR 702.16d, 704.5n: the Equipment becomes unattached and stays on the
// battlefield.
#[test]
fn red_equipment_falls_off_a_creature_that_gains_protection_from_red() {
    let mut state = two_player_game();
    let equipment = red_equipment(&mut state);
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.attach(equipment, creature);
    assert_eq!(state.equipped_creature(equipment), Some(creature));

    give_protection(&mut state, creature, Color::Red);
    state_based::check(&mut state);

    assert_eq!(state.equipped_creature(equipment), None);
    assert!(state.battlefield.contains(&equipment));
}

#[test]
fn red_equipment_stays_on_a_creature_with_protection_from_another_color() {
    let mut state = two_player_game();
    let equipment = red_equipment(&mut state);
    let creature = add_creature(&mut state, ALICE, 2, 2);
    state.attach(equipment, creature);

    give_protection(&mut state, creature, Color::Green);
    state_based::check(&mut state);

    assert_eq!(state.equipped_creature(equipment), Some(creature));
}
