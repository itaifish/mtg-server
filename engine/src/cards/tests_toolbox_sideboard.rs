use super::tests_affinity_support::is_on_battlefield;
use super::tests_control_support::choose_objects;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, object, permanent,
    power_toughness, resolve, tokens_named, ALICE, BOB,
};
use super::tests_toolbox_support::{bob_has_priority, bobs_turn, food};
use crate::engine::actions::{cast_spell_with, check_state_and_triggers, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const DECAY: &str = "Abrupt Decay";
const BOROMIR: &str = "Boromir, Warden of the Tower";
const CURE: &str = "Dewdrop Cure";
const TEEG: &str = "Gaddock Teeg";
const APPARITION: &str = "Skyclave Apparition";
const CHORD: &str = "Chord of Calling";
const WOLF: &str = "Young Wolf";
const FAMILIAR: &str = "Cauldron Familiar";
const SAMWISE: &str = "Samwise Gamgee";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const BAUBLE: &str = "Mishra's Bauble";
const ILLUSION: &str = "Illusion";
const GIFT: u32 = 0;

#[test]
fn abrupt_decay_destroys_a_nonland_permanent_with_mana_value_three_or_less() {
    let mut state = game();
    let decay = in_hand(&mut state, ALICE, DECAY);
    let samwise = permanent(&mut state, BOB, SAMWISE);
    let yawgmoth = permanent(&mut state, BOB, YAWGMOTH);
    let forest = permanent(&mut state, BOB, "Forest");
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    add_mana(&mut state, ALICE, ManaType::Green, 1);

    assert!(cast(&mut state, ALICE, decay, vec![object(yawgmoth)]).is_err());
    assert!(cast(&mut state, ALICE, decay, vec![object(forest)]).is_err());
    cast(&mut state, ALICE, decay, vec![object(samwise)]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, BOB), vec![samwise]);
}

// CR 101.2
#[test]
fn abrupt_decay_cant_be_countered() {
    let mut state = game();
    let decay = in_hand(&mut state, ALICE, DECAY);
    let counter = in_hand(&mut state, BOB, "Counterspell");
    let samwise = permanent(&mut state, BOB, SAMWISE);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 2);

    cast(&mut state, ALICE, decay, vec![object(samwise)]).unwrap();
    bob_has_priority(&mut state);
    cast(&mut state, BOB, counter, vec![object(decay)]).unwrap();
    settle(&mut state);

    assert!(graveyard(&state, BOB).contains(&samwise));
}

// CR 601.2h
#[test]
fn boromir_counters_an_opponents_spell_that_no_mana_was_spent_on() {
    let mut state = game();
    permanent(&mut state, ALICE, BOROMIR);
    let free = in_hand(&mut state, BOB, BAUBLE);
    let paid = in_hand(&mut state, BOB, WOLF);
    add_mana(&mut state, BOB, ManaType::Green, 1);
    bobs_turn(&mut state);

    cast(&mut state, BOB, free, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(graveyard(&state, BOB), vec![free]);

    cast(&mut state, BOB, paid, vec![]).unwrap();
    settle(&mut state);
    assert!(is_on_battlefield(&state, paid));
}

#[test]
fn boromir_leaves_his_controllers_free_spell_alone() {
    let mut state = game();
    permanent(&mut state, ALICE, BOROMIR);
    let free = in_hand(&mut state, ALICE, BAUBLE);

    cast(&mut state, ALICE, free, vec![]).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, free));
}

fn cast_cure(
    state: &mut GameState,
    cure: ObjectId,
    targets: &[ObjectId],
    gift: bool,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: cure,
            targets: Some(targets.iter().copied().map(object).collect()),
            optional_costs: Some(if gift { vec![GIFT] } else { vec![] }),
            ..Default::default()
        },
    )
}

#[test]
fn dewdrop_cure_returns_up_to_two_small_creature_cards() {
    let mut state = game();
    let cure = in_hand(&mut state, ALICE, CURE);
    let wolf = in_graveyard(&mut state, ALICE, WOLF);
    let familiar = in_graveyard(&mut state, ALICE, FAMILIAR);
    let top = in_library(&mut state, BOB, &["Forest"])[0];
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast_cure(&mut state, cure, &[wolf, familiar], false).unwrap();
    settle(&mut state);

    assert!(is_on_battlefield(&state, wolf) && is_on_battlefield(&state, familiar));
    assert!(!hand(&state, BOB).contains(&top));
}

// CR 702.174e, 702.174j: the opponent draws, then three cards return.
#[test]
fn dewdrop_cure_with_the_gift_returns_up_to_three_and_the_opponent_draws() {
    let mut state = game();
    let cure = in_hand(&mut state, ALICE, CURE);
    let cards = [
        in_graveyard(&mut state, ALICE, WOLF),
        in_graveyard(&mut state, ALICE, FAMILIAR),
        in_graveyard(&mut state, ALICE, SAMWISE),
    ];
    let top = in_library(&mut state, BOB, &["Forest"])[0];
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast_cure(&mut state, cure, &cards, true).unwrap();
    settle(&mut state);

    assert!(cards.iter().all(|card| is_on_battlefield(&state, *card)));
    assert_eq!(hand(&state, BOB), vec![top]);
}

// CR 603.6a: the cards enter at the same time, so Samwise sees the other
// nontoken creature enter.
#[test]
fn dewdrop_cure_returns_its_cards_at_the_same_time() {
    let mut state = game();
    let cure = in_hand(&mut state, ALICE, CURE);
    let wolf = in_graveyard(&mut state, ALICE, WOLF);
    let samwise = in_graveyard(&mut state, ALICE, SAMWISE);
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast_cure(&mut state, cure, &[wolf, samwise], false).unwrap();
    settle(&mut state);

    assert_eq!(tokens_named(&state, "Food").len(), 1);
}

#[test]
fn dewdrop_cure_cant_target_a_creature_card_with_mana_value_three() {
    let mut state = game();
    let cure = in_hand(&mut state, ALICE, CURE);
    let boromir = in_graveyard(&mut state, ALICE, BOROMIR);
    let theirs = in_graveyard(&mut state, BOB, WOLF);
    add_mana(&mut state, ALICE, ManaType::White, 3);

    assert!(cast_cure(&mut state, cure, &[boromir], false).is_err());
    assert!(cast_cure(&mut state, cure, &[theirs], false).is_err());
    cast_cure(&mut state, cure, &[], false).unwrap();
}

// CR 101.2: "can't be cast".
#[test]
fn gaddock_teeg_stops_big_noncreature_spells_and_spells_with_x() {
    let mut state = game();
    permanent(&mut state, ALICE, TEEG);
    let big = in_hand(&mut state, BOB, "Force of Vigor");
    let with_x = in_hand(&mut state, BOB, CHORD);
    let creature = in_hand(&mut state, BOB, YAWGMOTH);
    add_mana(&mut state, BOB, ManaType::Green, 4);
    add_mana(&mut state, BOB, ManaType::Black, 4);
    bobs_turn(&mut state);

    assert!(cast(&mut state, BOB, big, vec![]).is_err());
    let chord = cast_spell_with(
        &mut state,
        BOB,
        CastRequest {
            object_id: with_x,
            x: Some(0),
            ..Default::default()
        },
    );
    assert!(chord.is_err());
    cast(&mut state, BOB, creature, vec![]).unwrap();
}

#[test]
fn gaddock_teeg_lets_a_small_noncreature_spell_be_cast() {
    let mut state = game();
    let teeg = permanent(&mut state, ALICE, TEEG);
    let decay = in_hand(&mut state, BOB, DECAY);
    add_mana(&mut state, BOB, ManaType::Green, 1);
    add_mana(&mut state, BOB, ManaType::Black, 1);
    bobs_turn(&mut state);

    cast(&mut state, BOB, decay, vec![object(teeg)]).unwrap();
    resolve(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![teeg]);
}

// CR 607.2a
#[test]
fn skyclave_apparition_exiles_a_permanent_and_leaves_its_owner_an_illusion() {
    let mut state = game();
    let apparition = in_hand(&mut state, ALICE, APPARITION);
    let yawgmoth = permanent(&mut state, BOB, YAWGMOTH);
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast(&mut state, ALICE, apparition, vec![]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[yawgmoth]);
    resolve(&mut state);
    assert!(state.exile.contains(&yawgmoth));

    state.sacrifice(ALICE, apparition);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    let illusions = tokens_named(&state, ILLUSION);
    assert_eq!(illusions.len(), 1);
    assert_eq!(state.objects[&illusions[0]].controller(), BOB);
    assert_eq!(power_toughness(&state, illusions[0]), (4, 4));
    assert!(state.exile.contains(&yawgmoth));
}

// CR 601.2c: "up to one target".
#[test]
fn skyclave_apparition_with_no_target_leaves_no_illusion() {
    let mut state = game();
    let apparition = in_hand(&mut state, ALICE, APPARITION);
    permanent(&mut state, BOB, YAWGMOTH);
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast(&mut state, ALICE, apparition, vec![]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);
    settle(&mut state);
    state.sacrifice(ALICE, apparition);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(tokens_named(&state, ILLUSION).is_empty());
}

// CR 601.2c: with no legal target, "up to one target" names none.
#[test]
fn skyclave_apparition_cant_exile_a_token_a_land_or_a_big_permanent() {
    let mut state = game();
    let apparition = in_hand(&mut state, ALICE, APPARITION);
    permanent(&mut state, BOB, "Forest");
    permanent(&mut state, BOB, "Griselbrand");
    permanent(&mut state, ALICE, WOLF);
    food(&mut state, BOB);
    add_mana(&mut state, ALICE, ManaType::White, 3);

    cast(&mut state, ALICE, apparition, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.pending_decision.is_none());
}

// CR 607.2a: the second ability reads only the card exiled during the stay
// on the battlefield that ended.
#[test]
fn skyclave_apparition_that_returns_and_leaves_again_makes_no_second_illusion() {
    let mut state = game();
    let apparition = in_hand(&mut state, ALICE, APPARITION);
    let samwise = permanent(&mut state, BOB, SAMWISE);
    add_mana(&mut state, ALICE, ManaType::White, 3);
    cast(&mut state, ALICE, apparition, vec![]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[samwise]);
    resolve(&mut state);

    state.sacrifice(ALICE, apparition);
    check_state_and_triggers(&mut state);
    settle(&mut state);
    state.move_onto_battlefield(apparition, &ALICE.to_string());
    state.sacrifice(ALICE, apparition);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    let illusions = tokens_named(&state, ILLUSION);
    assert_eq!(illusions.len(), 1);
    assert_eq!(power_toughness(&state, illusions[0]), (2, 2));
}
