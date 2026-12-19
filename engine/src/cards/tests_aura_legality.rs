use super::tests_affinity_support::is_on_battlefield;
use super::tests_support::{game, in_hand, permanent, ALICE};
use crate::engine::state_based;
use crate::game::card::{CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::keyword::Keyword;
use crate::game::mana::Color;
use crate::game::state::GameState;

fn bestowed_phoenix(state: &mut GameState) -> (ObjectId, ObjectId) {
    let bears = permanent(state, ALICE, "Grizzly Bears");
    let phoenix = in_hand(state, ALICE, "Detective's Phoenix");
    state.enter_bestowed(phoenix, bears);
    state_based::check(state);
    assert!(state.objects[&phoenix].is_bestowed());
    (phoenix, bears)
}

fn affect_bears(
    state: &mut GameState,
    source: ObjectId,
    bears: ObjectId,
    layer: Layer,
    modification: Modification,
) {
    state.add_continuous_effect(ContinuousEffect::new(
        source,
        layer,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(bears),
        modification,
    ));
}

fn assert_fell_off_as_a_creature(state: &GameState, phoenix: ObjectId) {
    assert!(is_on_battlefield(state, phoenix));
    assert!(!state.objects[&phoenix].is_bestowed());
    assert!(state.objects[&phoenix].attached_to.is_none());
    assert!(state
        .effective_card(phoenix)
        .is_some_and(|card| card.card_types.contains(&CardType::Creature)));
}

// CR 303.4c, 704.5m, 702.103f: enchant creature makes a permanent that stops
// being a creature an illegal object, and the bestowed Aura becomes a
// creature.
#[test]
fn a_bestowed_aura_falls_off_a_permanent_that_stops_being_a_creature() {
    let mut state = game();
    let (phoenix, bears) = bestowed_phoenix(&mut state);

    affect_bears(
        &mut state,
        bears,
        bears,
        Layer::Type,
        Modification::SetTypes {
            card_types: Some(vec![CardType::Artifact]),
            subtypes: Some(vec![]),
            supertypes: None,
        },
    );
    state_based::check(&mut state);

    assert_fell_off_as_a_creature(&state, phoenix);
}

// CR 702.16c: a permanent with protection from red can't be enchanted by a
// red Aura.
#[test]
fn a_bestowed_aura_falls_off_a_creature_with_protection_from_its_color() {
    let mut state = game();
    let (phoenix, bears) = bestowed_phoenix(&mut state);

    affect_bears(
        &mut state,
        bears,
        bears,
        Layer::Ability,
        Modification::AddKeyword(Keyword::Protection(Color::Red.name().to_string())),
    );
    state_based::check(&mut state);

    assert_fell_off_as_a_creature(&state, phoenix);
}

#[test]
fn a_bestowed_aura_stays_on_a_creature_with_protection_from_another_color() {
    let mut state = game();
    let (phoenix, bears) = bestowed_phoenix(&mut state);

    affect_bears(
        &mut state,
        bears,
        bears,
        Layer::Ability,
        Modification::AddKeyword(Keyword::Protection(Color::Blue.name().to_string())),
    );
    state_based::check(&mut state);

    assert!(state.objects[&phoenix].is_bestowed());
    assert_eq!(
        state.objects[&phoenix]
            .attached_to
            .map(|attached| attached.object_id),
        Some(bears)
    );
}
