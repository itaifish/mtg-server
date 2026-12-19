use mtg_engine::cards::tests_affinity_support::{is_on_battlefield, plus_one_counters};
use mtg_engine::cards::tests_control_support::{choose_objects, legal_objects, library};
use mtg_engine::cards::tests_rakdos_support::settle;
use mtg_engine::cards::tests_support::{
    game, go_to_end_step, graveyard, in_library, permanent, resolve, ALICE, BOB,
};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::GameState;

use crate::conversions::pending_decision_info;

const RITUAL: &str = "Birthing Ritual";
const WOLF: &str = "Young Wolf";
const SAMWISE: &str = "Samwise Gamgee";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const GRIST: &str = "Grist, the Hunger Tide";
const LOOKED: usize = 7;

/// Alice's library with eight cards. The first of the returned cards is the
/// eighth from the top, which the ritual does not look at.
fn library_of_eight(state: &mut GameState) -> Vec<ObjectId> {
    in_library(
        state,
        ALICE,
        &[
            "Forest", "Forest", "Forest", GRIST, "Forest", YAWGMOTH, SAMWISE, "Forest",
        ],
    )
}

#[test]
fn the_sacrifice_decision_shows_the_cards_that_were_looked_at() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let cards = library_of_eight(&mut state);

    go_to_end_step(&mut state);
    resolve(&mut state);

    let pending = state.pending_decision.clone().unwrap();
    let decision = pending_decision_info(&state, &pending);
    let objects = decision.decision.as_choose_objects().unwrap();
    let shown: Vec<i64> = objects.cards.iter().map(|card| card.object_id).collect();
    assert_eq!(pending.prompt, "You may sacrifice a creature");
    assert_eq!(objects.legal_targets.len(), 1);
    assert!(shown.contains(&(wolf as i64)));
    assert!(!shown.contains(&(cards[0] as i64)));
    for card in &cards[1..] {
        assert!(shown.contains(&(*card as i64)));
    }
}

#[test]
fn birthing_ritual_trades_a_creature_for_one_that_costs_one_more() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let cards = library_of_eight(&mut state);
    let (grist, yawgmoth, samwise) = (cards[3], cards[5], cards[6]);

    go_to_end_step(&mut state);
    resolve(&mut state);
    assert_eq!(legal_objects(&state), vec![wolf]);
    choose_objects(&mut state, ALICE, &[wolf]);

    // Young Wolf has mana value 1, so X is 2.
    let legal = legal_objects(&state);
    assert!(legal.contains(&samwise));
    assert!(!legal.contains(&yawgmoth) && !legal.contains(&grist));
    choose_objects(&mut state, ALICE, &[samwise]);
    settle(&mut state);

    assert!(is_on_battlefield(&state, samwise));
    // CR 702.93a: the sacrificed Young Wolf came back.
    assert_eq!(plus_one_counters(&state, wolf), 1);
    let remaining = library(&state, ALICE);
    assert_eq!(remaining.len(), LOOKED);
    assert_eq!(remaining.last(), Some(&cards[0]));
}

// CR 113.6: Grist is a creature card among the cards looked at.
#[test]
fn birthing_ritual_can_put_grist_onto_the_battlefield() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let samwise = permanent(&mut state, ALICE, SAMWISE);
    let cards = library_of_eight(&mut state);
    let (grist, yawgmoth) = (cards[3], cards[5]);

    go_to_end_step(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[samwise]);

    // Samwise has mana value 2, so X is 3.
    let legal = legal_objects(&state);
    assert!(legal.contains(&grist) && !legal.contains(&yawgmoth));
    choose_objects(&mut state, ALICE, &[grist]);

    assert!(is_on_battlefield(&state, grist));
    assert_eq!(graveyard(&state, ALICE), vec![samwise]);
}

#[test]
fn birthing_ritual_puts_the_seven_cards_on_the_bottom_when_nothing_is_sacrificed() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let cards = library_of_eight(&mut state);

    go_to_end_step(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);

    assert!(state.pending_decision.is_none());
    assert!(is_on_battlefield(&state, wolf));
    let remaining = library(&state, ALICE);
    assert_eq!(remaining.len(), cards.len());
    assert_eq!(remaining.last(), Some(&cards[0]));
}

#[test]
fn birthing_ritual_may_sacrifice_and_put_nothing() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    let samwise = permanent(&mut state, ALICE, SAMWISE);
    let cards = library_of_eight(&mut state);

    go_to_end_step(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[samwise]);
    choose_objects(&mut state, ALICE, &[]);

    assert_eq!(graveyard(&state, ALICE), vec![samwise]);
    assert_eq!(library(&state, ALICE).len(), cards.len());
}

// CR 603.4: "if you control a creature".
#[test]
fn birthing_ritual_does_not_trigger_with_no_creature() {
    let mut state = game();
    permanent(&mut state, ALICE, RITUAL);
    permanent(&mut state, BOB, WOLF);
    let cards = library_of_eight(&mut state);

    go_to_end_step(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(library(&state, ALICE), cards);
}

#[test]
fn birthing_ritual_does_not_trigger_in_an_opponents_end_step() {
    let mut state = game();
    permanent(&mut state, BOB, RITUAL);
    permanent(&mut state, BOB, WOLF);

    go_to_end_step(&mut state);

    assert!(state.stack.is_empty());
}
