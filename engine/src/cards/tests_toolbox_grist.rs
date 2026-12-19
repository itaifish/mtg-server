use super::tests_affinity_support::is_on_battlefield;
use super::tests_control_support::{choose_objects, legal_objects, library};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, graveyard, in_graveyard, in_hand, in_library, life, object, permanent,
    power_toughness, resolve, tokens_named, ALICE, BOB,
};
use super::tests_toolbox_support::bob_has_priority;
use crate::engine::actions::activate_ability;
use crate::game::card::CardType;
use crate::game::mana::ManaType;

const GRIST: &str = "Grist, the Hunger Tide";
const INSECT: &str = "Insect";
const WOLF: &str = "Young Wolf";
const MITE: &str = "Haywire Mite";
const LIONS: &str = "Savannah Lions";
const PLUS: usize = 0;
const SACRIFICE: usize = 1;
const DRAIN: usize = 2;
const GRIST_LOYALTY: u32 = 3;
/// Enough loyalty for Grist to stay on the battlefield after -5.
const DRAIN_LOYALTY: u32 = 6;
const STARTING_LIFE: i32 = 20;

// CR 113.6
#[test]
fn grist_is_a_one_one_insect_creature_card_off_the_battlefield() {
    let mut state = game();
    let cards = [
        in_hand(&mut state, ALICE, GRIST),
        in_graveyard(&mut state, ALICE, GRIST),
        in_library(&mut state, ALICE, &[GRIST])[0],
    ];

    for card in cards {
        let effective = state.effective_card(card).unwrap();
        assert!(effective.card_types.contains(&CardType::Creature));
        assert!(effective.card_types.contains(&CardType::Planeswalker));
        assert!(effective.subtypes.iter().any(|subtype| subtype == INSECT));
        assert_eq!(power_toughness(&state, card), (1, 1));
    }
}

#[test]
fn grist_on_the_battlefield_is_a_planeswalker_and_no_creature() {
    let mut state = game();
    let grist = in_hand(&mut state, ALICE, GRIST);
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    cast(&mut state, ALICE, grist, vec![]).unwrap();
    let spell = state.effective_card(grist).unwrap();
    assert!(spell.card_types.contains(&CardType::Creature));
    resolve(&mut state);

    let effective = state.effective_card(grist).unwrap();
    assert_eq!(effective.card_types, vec![CardType::Planeswalker]);
    assert_eq!(effective.power, None);
    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY);
}

// CR 113.6: Grist on the stack is a creature spell, so a spell that
// counters a noncreature spell can't target it.
#[test]
fn grist_on_the_stack_is_a_creature_spell() {
    let mut state = game();
    let grist = in_hand(&mut state, ALICE, GRIST);
    let denial = in_hand(&mut state, BOB, "Stubborn Denial");
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);

    cast(&mut state, ALICE, grist, vec![]).unwrap();
    bob_has_priority(&mut state);

    assert!(cast(&mut state, BOB, denial, vec![object(grist)]).is_err());
}

#[test]
fn grist_creates_an_insect_and_mills_a_card() {
    let mut state = game();
    let grist = permanent(&mut state, ALICE, GRIST);
    let cards = in_library(&mut state, ALICE, &["Forest", "Plains"]);

    activate_ability(&mut state, ALICE, grist, PLUS, vec![], &[]).unwrap();
    settle(&mut state);

    let insects = tokens_named(&state, INSECT);
    assert_eq!(insects.len(), 1);
    assert_eq!(power_toughness(&state, insects[0]), (1, 1));
    assert_eq!(graveyard(&state, ALICE), vec![cards[1]]);
    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY + 1);
}

// "If an Insect card was milled this way, put a loyalty counter on Grist
// and repeat this process."
#[test]
fn grist_repeats_the_process_for_each_insect_card_milled() {
    let mut state = game();
    let grist = permanent(&mut state, ALICE, GRIST);
    let cards = in_library(&mut state, ALICE, &["Forest", "Plains", GRIST, MITE]);

    activate_ability(&mut state, ALICE, grist, PLUS, vec![], &[]).unwrap();
    settle(&mut state);

    assert_eq!(tokens_named(&state, INSECT).len(), 3);
    assert_eq!(graveyard(&state, ALICE), vec![cards[3], cards[2], cards[1]]);
    assert_eq!(library(&state, ALICE), vec![cards[0]]);
    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY + 3);
}

// CR 603.12: the target is chosen once the creature is sacrificed.
#[test]
fn grist_sacrifices_a_creature_to_destroy_a_creature_or_planeswalker() {
    let mut state = game();
    let grist = permanent(&mut state, ALICE, GRIST);
    let wolf = permanent(&mut state, ALICE, LIONS);
    let lions = permanent(&mut state, BOB, LIONS);

    activate_ability(&mut state, ALICE, grist, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);
    assert_eq!(legal_objects(&state), vec![wolf]);
    choose_objects(&mut state, ALICE, &[wolf]);
    let legal = legal_objects(&state);
    assert!(legal.contains(&lions) && legal.contains(&grist));
    choose_objects(&mut state, ALICE, &[lions]);
    settle(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![lions]);
    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY - 2);
}

#[test]
fn grist_destroys_nothing_when_no_creature_is_sacrificed() {
    let mut state = game();
    let grist = permanent(&mut state, ALICE, GRIST);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let lions = permanent(&mut state, BOB, LIONS);

    activate_ability(&mut state, ALICE, grist, SACRIFICE, vec![], &[]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);

    assert!(state.pending_decision.is_none() && state.stack.is_empty());
    assert!(is_on_battlefield(&state, wolf) && is_on_battlefield(&state, lions));
}

// CR 113.6: a Grist card in the graveyard is a creature card.
#[test]
fn grist_drains_for_each_creature_card_in_your_graveyard() {
    let mut state = game();
    let grist = permanent(&mut state, ALICE, GRIST);
    state.objects.get_mut(&grist).unwrap().loyalty_counters = DRAIN_LOYALTY;
    in_graveyard(&mut state, ALICE, WOLF);
    in_graveyard(&mut state, ALICE, GRIST);
    in_graveyard(&mut state, ALICE, "Forest");
    in_graveyard(&mut state, BOB, WOLF);

    activate_ability(&mut state, ALICE, grist, DRAIN, vec![], &[]).unwrap();
    settle(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}
