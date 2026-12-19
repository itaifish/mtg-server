use super::check;
use crate::engine::actions::resolve_choice;
use crate::game::card::{CardDefinition, CardType, Supertype};
use crate::game::counter::CounterType;
use crate::game::effect::TokenDefinition;
use crate::game::event::DamageTarget;
use crate::game::keyword::Keyword;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::{DecisionAnswer, GameState, GameStatus};
use crate::game::zone::ZoneType;

fn on_battlefield(state: &mut GameState, owner: &str, definition: CardDefinition) -> u64 {
    let id = add_object(state, owner, definition);
    state.move_object(id, ZoneType::Battlefield);
    id
}

fn legendary(name: &str) -> CardDefinition {
    CardDefinition {
        name: name.into(),
        card_types: vec![CardType::Creature],
        supertypes: vec![Supertype::Legendary],
        power: Some(2),
        toughness: Some(2),
        ..Default::default()
    }
}

#[test]
fn legend_rule_lets_the_controller_choose_which_to_keep() {
    let mut state = two_player_game();
    let oldest = on_battlefield(&mut state, "alice", legendary("Ragavan"));
    let newest = on_battlefield(&mut state, "alice", legendary("Ragavan"));

    check(&mut state);
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, "alice");
    assert!(state.battlefield.contains(&oldest) && state.battlefield.contains(&newest));

    resolve_choice(
        &mut state,
        "alice",
        DecisionAnswer::Objects(vec![SpellTarget::Object(newest)]),
    )
    .unwrap();

    assert!(state.pending_decision.is_none());
    assert!(state.battlefield.contains(&newest));
    assert!(state.player_zones["alice"].graveyard.contains(&oldest));
}

#[test]
fn legend_rule_allows_different_names_and_controllers() {
    let mut state = two_player_game();
    let alice_legend = on_battlefield(&mut state, "alice", legendary("Ragavan"));
    let other_name = on_battlefield(&mut state, "alice", legendary("Ajani"));
    let bob_legend = on_battlefield(&mut state, "bob", legendary("Ragavan"));

    check(&mut state);

    assert!(state.battlefield.contains(&alice_legend));
    assert!(state.battlefield.contains(&other_name));
    assert!(state.battlefield.contains(&bob_legend));
}

#[test]
fn planeswalker_with_zero_loyalty_is_put_into_the_graveyard() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, "alice", 1, 1);
    let planeswalker = on_battlefield(
        &mut state,
        "bob",
        CardDefinition {
            name: "Ajani".into(),
            card_types: vec![CardType::Planeswalker],
            loyalty: Some(2),
            ..Default::default()
        },
    );
    assert_eq!(state.objects[&planeswalker].loyalty_counters, 2);

    state.deal_damage(source, DamageTarget::Object(planeswalker), 2, false);
    check(&mut state);

    assert_eq!(state.objects[&planeswalker].loyalty_counters, 0);
    assert!(!state.battlefield.contains(&planeswalker));
    assert!(state.player_zones["bob"].graveyard.contains(&planeswalker));
}

#[test]
fn drawing_from_an_empty_library_loses_at_the_next_check() {
    let mut state = two_player_game();
    assert!(!state.draw_card("alice"));
    assert!(state.players[0].drew_from_empty_library);

    check(&mut state);

    assert!(state.players[0].has_lost);
    assert_eq!(state.status, GameStatus::Finished);
}

#[test]
fn plus_and_minus_counters_annihilate() {
    let mut state = two_player_game();
    let id = add_creature(&mut state, "alice", 2, 2);
    let card = state.objects.get_mut(&id).unwrap();
    card.add_counters(CounterType::plus_one_plus_one(), 3);
    card.add_counters(CounterType::minus_one_minus_one(), 2);

    check(&mut state);

    assert_eq!(
        state.objects[&id].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
    assert_eq!(
        state.objects[&id].counter_count(&CounterType::minus_one_minus_one()),
        0
    );
}

#[test]
fn indestructible_ignores_lethal_damage_and_deathtouch() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, "bob", 1, 1);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Deathtouch, 1);
    let target = add_creature(&mut state, "alice", 5, 5);
    state
        .objects
        .get_mut(&target)
        .unwrap()
        .keywords
        .insert(Keyword::Indestructible, 1);

    state.deal_damage(source, DamageTarget::Object(target), 1, false);
    check(&mut state);

    assert!(state.battlefield.contains(&target));
    assert_eq!(state.objects[&target].damage_marked, 1);
}

#[test]
fn indestructible_does_not_save_a_creature_with_zero_toughness() {
    let mut state = two_player_game();
    let id = add_creature(&mut state, "alice", 1, 0);
    state
        .objects
        .get_mut(&id)
        .unwrap()
        .keywords
        .insert(Keyword::Indestructible, 1);

    check(&mut state);

    assert!(!state.battlefield.contains(&id));
    assert!(state.player_zones["alice"].graveyard.contains(&id));
}

#[test]
fn deathtouch_damage_destroys_at_the_next_check() {
    let mut state = two_player_game();
    let source = add_creature(&mut state, "alice", 1, 1);
    state
        .objects
        .get_mut(&source)
        .unwrap()
        .keywords
        .insert(Keyword::Deathtouch, 1);
    let target = add_creature(&mut state, "bob", 5, 5);

    state.deal_damage(source, DamageTarget::Object(target), 1, false);
    assert!(state.objects[&target].damaged_by_deathtouch);

    check(&mut state);

    assert!(!state.battlefield.contains(&target));
    assert!(state.player_zones["bob"].graveyard.contains(&target));
}

#[test]
fn token_outside_the_battlefield_ceases_to_exist() {
    let mut state = two_player_game();
    let definition: CardDefinition = TokenDefinition {
        name: "Cat".into(),
        card_types: vec![CardType::Creature],
        subtypes: vec!["Cat".into()],
        colors: vec![],
        power: Some(1),
        toughness: Some(1),
        keywords: Default::default(),
        abilities: Default::default(),
    }
    .into();
    let id = on_battlefield(&mut state, "alice", definition);
    state.send_to_graveyard(id);

    check(&mut state);

    assert!(!state.objects.contains_key(&id));
    assert!(!state.player_zones["alice"].graveyard.contains(&id));
}
