use super::tests_living_end_support::{yes_or_no, NO, YES};
use super::tests_support::{
    add_mana, cast, game, graveyard, in_graveyard, in_hand, in_library, permanent, power_toughness,
    resolve, ALICE, BOB,
};
use crate::game::card::ObjectId;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

fn library(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].library.clone()
}

fn cast_violent_outburst(state: &mut GameState) -> ObjectId {
    let outburst = in_hand(state, ALICE, "Violent Outburst");
    add_mana(state, ALICE, ManaType::Red, 1);
    add_mana(state, ALICE, ManaType::Green, 2);
    cast(state, ALICE, outburst, vec![]).unwrap();
    outburst
}

// CR 702.85a
#[test]
fn violent_outburst_cascades_past_lands_and_costlier_cards_into_living_end() {
    let mut state = game();
    let cards = in_library(
        &mut state,
        ALICE,
        &["Island", "Living End", "Generous Ent", "Forest"],
    );
    let (living_end, ent, forest) = (cards[1], cards[2], cards[3]);
    let outburst = cast_violent_outburst(&mut state);

    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);

    assert!(
        state.stack.contains(&living_end),
        "Living End is cast above the cascading spell"
    );
    assert!(state.stack.contains(&outburst));
    let library = library(&state, ALICE);
    assert_eq!(&library[2..], &[cards[0]]);
    assert!(library[..2].contains(&ent) && library[..2].contains(&forest));
}

#[test]
fn a_declined_cascade_puts_the_found_card_on_the_bottom_too() {
    let mut state = game();
    let cards = in_library(&mut state, ALICE, &["Island", "Living End", "Forest"]);
    cast_violent_outburst(&mut state);

    resolve(&mut state);
    yes_or_no(&mut state, ALICE, NO);

    let library = library(&state, ALICE);
    assert_eq!(library.len(), 3);
    assert_eq!(library[2], cards[0]);
    assert!(state.exile.is_empty());
}

#[test]
fn shardless_agent_cascades_and_a_card_of_equal_mana_value_is_passed_over() {
    let mut state = game();
    let cards = in_library(&mut state, ALICE, &["Living End", "Endurance", "Subtlety"]);
    let agent = in_hand(&mut state, ALICE, "Shardless Agent");
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    cast(&mut state, ALICE, agent, vec![]).unwrap();

    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);

    assert!(state.stack.contains(&cards[0]));
    assert!(!state.exile.contains(&cards[1]) && !state.exile.contains(&cards[2]));
}

// CR 702.85a: cascade finds nothing in a library of lands.
#[test]
fn cascade_into_a_library_of_lands_bottoms_them_all() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Forest", "Island"]);
    cast_violent_outburst(&mut state);

    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert_eq!(library(&state, ALICE).len(), 2);
    assert!(state.exile.is_empty());
}

#[test]
fn living_end_swaps_every_graveyard_creature_with_every_battlefield_creature() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Living End"]);
    let ent = in_graveyard(&mut state, ALICE, "Generous Ent");
    let wraith = in_graveyard(&mut state, ALICE, "Street Wraith");
    let bob_dead = in_graveyard(&mut state, BOB, "Grizzly Bears");
    let bob_land = in_graveyard(&mut state, BOB, "Island");
    let alice_bear = permanent(&mut state, ALICE, "Grizzly Bears");
    let bob_bear = permanent(&mut state, BOB, "Grizzly Bears");
    cast_violent_outburst(&mut state);

    resolve(&mut state);
    yes_or_no(&mut state, ALICE, YES);
    resolve(&mut state);

    for returned in [ent, wraith, bob_dead] {
        assert!(state.battlefield.contains(&returned), "{returned}");
    }
    assert_eq!(state.objects[&bob_dead].controller(), BOB);
    assert!(graveyard(&state, ALICE).contains(&alice_bear));
    assert!(graveyard(&state, BOB).contains(&bob_bear));
    assert!(graveyard(&state, BOB).contains(&bob_land));

    while !state.stack.is_empty() && state.pending_decision.is_none() {
        resolve(&mut state);
    }
    assert_eq!(
        power_toughness(&state, ent),
        (6, 7),
        "Outburst resolves last"
    );
}

// CR 307.5: under Teferi, Time Raveler the cascaded card can't be cast.
#[test]
fn teferi_stops_the_cascaded_card_and_it_goes_to_the_bottom() {
    let mut state = game();
    permanent(&mut state, BOB, "Teferi, Time Raveler");
    let cards = in_library(&mut state, ALICE, &["Island", "Living End"]);
    let outburst = in_hand(&mut state, ALICE, "Violent Outburst");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    cast(&mut state, ALICE, outburst, vec![]).unwrap();

    resolve(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(!state.stack.contains(&cards[1]));
    assert_eq!(library(&state, ALICE)[1], cards[0]);
}
