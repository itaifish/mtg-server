use std::collections::HashMap;

use super::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification, StaticContinuous};
use crate::game::ability::{StaticAbility, FOREST, ISLAND, MOUNTAIN, PLAINS};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::{ControllerFilter, Filter};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn land(types: &[&str]) -> CardDefinition {
    CardDefinition {
        name: "Test Land".into(),
        card_types: vec![CardType::Land],
        subtypes: types.iter().map(|land_type| (*land_type).into()).collect(),
        ..Default::default()
    }
}

fn creature(colors: &[Color]) -> CardDefinition {
    CardDefinition {
        name: "Test Creature".into(),
        card_types: vec![CardType::Creature],
        colors: colors.to_vec(),
        power: Some(1),
        toughness: Some(1),
        ..Default::default()
    }
}

fn with_static(mut definition: CardDefinition, ability: StaticContinuous) -> CardDefinition {
    definition.abilities.static_abilities =
        HashMap::from([(ZoneType::Battlefield, vec![StaticAbility::from(ability)])]);
    definition
}

/// A creature whose power and toughness are its controller's domain count.
fn domain_creature() -> CardDefinition {
    with_static(
        creature(&[]),
        StaticContinuous {
            layer: Layer::PowerToughnessA,
            affected: AffectedSelector::Source,
            modification: Modification::SetPTToDomain,
            condition: None,
        },
    )
}

/// An enchantment that gives trample to each green creature its controller
/// controls.
fn green_creatures_trample() -> CardDefinition {
    with_static(
        CardDefinition {
            name: "Test Enchantment".into(),
            card_types: vec![CardType::Enchantment],
            ..Default::default()
        },
        StaticContinuous {
            layer: Layer::Ability,
            affected: AffectedSelector::Matching {
                controller: ControllerFilter::You,
                filters: vec![
                    Filter::Extended(ExtendedFilter::CardType(CardType::Creature)),
                    Filter::HasColor(Color::Green),
                ],
            },
            modification: Modification::AddKeyword(Keyword::Trample),
            condition: None,
        },
    )
}

fn put(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

fn power_toughness(state: &GameState, id: ObjectId) -> (i32, i32) {
    let card = state.effective_card(id).unwrap();
    (card.power.unwrap(), card.toughness.unwrap())
}

// CR 207.2c: a land with two basic land types counts for both, and a type
// two lands share counts once.
#[test]
fn domain_counts_each_basic_land_type_once_among_your_lands() {
    let mut state = two_player_game();
    assert_eq!(state.domain_count(ALICE), 0);
    put(&mut state, ALICE, land(&[ISLAND, MOUNTAIN]));
    put(&mut state, ALICE, land(&[MOUNTAIN]));
    put(&mut state, ALICE, land(&["Tower"]));
    put(&mut state, BOB, land(&[FOREST]));

    assert_eq!(state.domain_count(ALICE), 2);
    assert_eq!(state.domain_count(BOB), 1);
}

// A creature with the subtype of a land type is not a land.
#[test]
fn domain_ignores_the_subtypes_of_nonland_permanents() {
    let mut state = two_player_game();
    let mut odd = creature(&[]);
    odd.subtypes = vec![FOREST.into()];
    put(&mut state, ALICE, odd);
    assert_eq!(state.domain_count(ALICE), 0);
}

// CR 613.4a: the characteristic-defining ability reads land types after
// layer 4, so a land that became a Mountain counts as a Mountain only.
#[test]
fn a_domain_sized_creature_reads_land_types_after_type_changing_effects() {
    let mut state = two_player_game();
    let dual = put(&mut state, ALICE, land(&[PLAINS, ISLAND]));
    put(&mut state, ALICE, land(&[FOREST]));
    let creature = put(&mut state, ALICE, domain_creature());
    assert_eq!(power_toughness(&state, creature), (3, 3));

    state.add_continuous_effect(ContinuousEffect::new(
        creature,
        Layer::Type,
        Duration::Indefinite,
        AffectedSelector::Object(dual),
        Modification::SetLandTypes(vec![MOUNTAIN.into()]),
    ));

    assert_eq!(power_toughness(&state, creature), (2, 2));
    assert_eq!(state.domain_count(ALICE), 2);
}

#[test]
fn a_domain_sized_creature_counts_the_lands_of_its_controller_only() {
    let mut state = two_player_game();
    put(&mut state, BOB, land(&[PLAINS, ISLAND]));
    put(&mut state, ALICE, land(&[FOREST]));
    let creature = put(&mut state, ALICE, domain_creature());
    assert_eq!(power_toughness(&state, creature), (1, 1));
}

// CR 611.3a: the set of affected permanents is not fixed.
#[test]
fn a_matching_selector_affects_your_permanents_that_pass_its_filters() {
    let mut state = two_player_game();
    put(&mut state, ALICE, green_creatures_trample());
    let green = put(&mut state, ALICE, creature(&[Color::Green]));
    let red = put(&mut state, ALICE, creature(&[Color::Red]));
    let theirs = put(&mut state, BOB, creature(&[Color::Green]));

    assert!(state.has_effective_keyword(green, &Keyword::Trample));
    assert!(!state.has_effective_keyword(red, &Keyword::Trample));
    assert!(!state.has_effective_keyword(theirs, &Keyword::Trample));
}

// CR 613.1e, 613.1f: a color set in layer 5 is read by layer 6.
#[test]
fn a_matching_selector_reads_colors_set_by_an_earlier_layer() {
    let mut state = two_player_game();
    let source = put(&mut state, ALICE, green_creatures_trample());
    let red = put(&mut state, ALICE, creature(&[Color::Red]));
    let green = put(&mut state, ALICE, creature(&[Color::Green]));

    state.add_continuous_effect(ContinuousEffect::new(
        source,
        Layer::Color,
        Duration::Indefinite,
        AffectedSelector::Objects(vec![red, green]),
        Modification::SetColors(vec![Color::Green]),
    ));
    assert!(state.has_effective_keyword(red, &Keyword::Trample));

    state.add_continuous_effect(ContinuousEffect::new(
        source,
        Layer::Color,
        Duration::Indefinite,
        AffectedSelector::Object(green),
        Modification::SetColors(vec![Color::Blue]),
    ));
    assert!(!state.has_effective_keyword(green, &Keyword::Trample));
}
