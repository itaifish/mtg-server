use super::tests_support::{custom_permanent, game, in_hand, permanent, ALICE};
use crate::engine::actions::play_land;
use crate::game::card::{CardDefinition, CardType, Supertype};

#[test]
fn theorists_sanctum_enters_tapped_without_a_jace() {
    let mut state = game();
    let sanctum = in_hand(&mut state, ALICE, "Theorist's Sanctum");

    play_land(&mut state, ALICE, sanctum).unwrap();

    assert!(state.battlefield.contains(&sanctum));
    assert!(state.objects[&sanctum].tapped);
}

#[test]
fn theorists_sanctum_stays_tapped_for_a_non_jace_planeswalker() {
    let mut state = game();
    let sanctum = in_hand(&mut state, ALICE, "Theorist's Sanctum");
    permanent(&mut state, ALICE, "Kaito, Bane of Nightmares");

    play_land(&mut state, ALICE, sanctum).unwrap();

    assert!(state.objects[&sanctum].tapped);
}

#[test]
fn theorists_sanctum_enters_untapped_with_a_jace_planeswalker() {
    let mut state = game();
    let sanctum = in_hand(&mut state, ALICE, "Theorist's Sanctum");
    let jace = CardDefinition {
        name: "Test Jace".into(),
        card_types: vec![CardType::Planeswalker],
        subtypes: vec!["Jace".into()],
        supertypes: vec![Supertype::Legendary],
        loyalty: Some(3),
        ..Default::default()
    };
    custom_permanent(&mut state, ALICE, jace);

    play_land(&mut state, ALICE, sanctum).unwrap();

    assert!(!state.objects[&sanctum].tapped);
}

#[test]
fn misty_rainforest_finds_an_island_or_a_forest() {
    let mut state = game();
    let misty = permanent(&mut state, ALICE, "Misty Rainforest");
    let forest = crate::cards::tests_support::in_library(&mut state, ALICE, &["Forest"])[0];

    crate::engine::actions::activate_ability(&mut state, ALICE, misty, 0, vec![], &[]).unwrap();
    crate::cards::tests_support::resolve(&mut state);
    crate::cards::tests_support::answer(
        &mut state,
        ALICE,
        crate::game::state::DecisionAnswer::Modes(vec![0]),
    );

    assert!(state.battlefield.contains(&forest));
}
