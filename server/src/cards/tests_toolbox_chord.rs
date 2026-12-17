use super::tests_affinity_support::{choose, is_on_battlefield};
use super::tests_control_support::{choose_objects, is_tapped, legal_objects};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, game, graveyard, in_hand, in_library, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionKind, GameState};

const CHORD: &str = "Chord of Calling";
const WOLF: &str = "Young Wolf";
const GOOSE: &str = "Gilded Goose";
const FEEDER: &str = "Carrion Feeder";
const SAMWISE: &str = "Samwise Gamgee";
const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const GRIST: &str = "Grist, the Hunger Tide";
const GRIST_LOYALTY: u32 = 3;
const FIND_NOTHING: &str = "Find nothing";

fn cast_chord(state: &mut GameState, chord: ObjectId, x: u32) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: chord,
            x: Some(x),
            ..Default::default()
        },
    )
    .unwrap();
}

fn search_options(state: &GameState) -> Vec<String> {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        DecisionKind::ChooseMode { options, .. } => options.clone(),
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

#[test]
fn chord_of_calling_finds_a_creature_with_mana_value_x_or_less() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let cards = in_library(&mut state, ALICE, &[YAWGMOTH, SAMWISE, "Forest"]);
    add_mana(&mut state, ALICE, ManaType::Green, 5);

    cast_chord(&mut state, chord, 2);
    assert!(state.pending_decision.is_none());
    resolve(&mut state);

    // CR 701.23b: the search may find nothing.
    assert_eq!(search_options(&state), vec![SAMWISE, FIND_NOTHING]);
    choose(&mut state, ALICE, SAMWISE);
    assert!(is_on_battlefield(&state, cards[1]));
    assert_eq!(graveyard(&state, ALICE), vec![chord]);
}

// CR 702.51a: a creature pays for one mana of its color or for {1}.
#[test]
fn chord_of_calling_taps_creatures_for_the_whole_cost() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let green = [
        permanent(&mut state, ALICE, WOLF),
        permanent(&mut state, ALICE, WOLF),
        permanent(&mut state, ALICE, GOOSE),
    ];
    let black = permanent(&mut state, ALICE, FEEDER);
    let theirs = permanent(&mut state, BOB, WOLF);
    let found = in_library(&mut state, ALICE, &[WOLF])[0];

    cast_chord(&mut state, chord, 1);
    let legal = legal_objects(&state);
    assert!(legal.contains(&black) && !legal.contains(&theirs));
    let mut all = green.to_vec();
    all.push(black);
    choose_objects(&mut state, ALICE, &all);

    assert!(all.iter().all(|creature| is_tapped(&state, *creature)));
    assert!(state.stack.contains(&chord));
    settle(&mut state);
    assert!(is_on_battlefield(&state, found));
}

// CR 702.51a: a creature that is not green can pay only for generic mana.
#[test]
fn chord_of_calling_offers_only_green_creatures_for_green_mana() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let green = permanent(&mut state, ALICE, WOLF);
    let black = permanent(&mut state, ALICE, FEEDER);
    add_mana(&mut state, ALICE, ManaType::Green, 2);

    cast_chord(&mut state, chord, 0);

    assert_eq!(legal_objects(&state), vec![green]);
    choose_objects(&mut state, ALICE, &[green]);
    assert!(is_tapped(&state, green) && !is_tapped(&state, black));
    assert!(state.stack.contains(&chord));
}

#[test]
fn chord_of_calling_is_dropped_when_two_creatures_are_tapped_for_one_generic_mana() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let first = permanent(&mut state, ALICE, FEEDER);
    let second = permanent(&mut state, ALICE, FEEDER);
    add_mana(&mut state, ALICE, ManaType::Green, 3);

    cast_chord(&mut state, chord, 1);
    choose_objects(&mut state, ALICE, &[first, second]);

    assert!(!state.stack.contains(&chord));
    assert!(!is_tapped(&state, first) && !is_tapped(&state, second));
}

// CR 702.51a: convoke taps the creature without {T}, so a creature that
// came under its controller's control this turn can pay.
#[test]
fn chord_of_calling_taps_a_creature_with_summoning_sickness() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let wolf = permanent(&mut state, ALICE, WOLF);
    state.objects.get_mut(&wolf).unwrap().summoning_sick = true;
    add_mana(&mut state, ALICE, ManaType::Green, 2);

    cast_chord(&mut state, chord, 0);
    choose_objects(&mut state, ALICE, &[wolf]);

    assert!(is_tapped(&state, wolf));
    assert!(state.stack.contains(&chord));
}

#[test]
fn chord_of_calling_can_be_paid_with_mana_alone() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let wolf = permanent(&mut state, ALICE, WOLF);
    add_mana(&mut state, ALICE, ManaType::Green, 3);

    cast_chord(&mut state, chord, 0);
    choose_objects(&mut state, ALICE, &[]);

    assert!(!is_tapped(&state, wolf));
    assert!(state.stack.contains(&chord));
}

// CR 601.2h: no mana was spent on a spell that creatures paid for in full.
#[test]
fn chord_of_calling_paid_by_creatures_alone_is_countered_by_vexing_bauble() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let wolves = [
        permanent(&mut state, ALICE, WOLF),
        permanent(&mut state, ALICE, WOLF),
        permanent(&mut state, ALICE, WOLF),
    ];
    permanent(&mut state, BOB, "Vexing Bauble");

    cast_chord(&mut state, chord, 0);
    choose_objects(&mut state, ALICE, &wolves);
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![chord]);
}

// CR 113.6: Grist is a creature card in the library.
#[test]
fn chord_of_calling_finds_grist_and_it_enters_as_a_planeswalker() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    let grist = in_library(&mut state, ALICE, &[GRIST])[0];
    add_mana(&mut state, ALICE, ManaType::Green, 6);

    cast_chord(&mut state, chord, 3);
    resolve(&mut state);
    choose(&mut state, ALICE, GRIST);

    assert!(is_on_battlefield(&state, grist));
    let card = state.effective_card(grist).unwrap();
    assert_eq!(card.card_types, vec![CardType::Planeswalker]);
    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY);
}

// CR 107.3a: the creatures that can convoke count toward the X on offer.
#[test]
fn chord_of_calling_offers_an_x_that_creatures_can_pay_for() {
    let mut state = game();
    let chord = in_hand(&mut state, ALICE, CHORD);
    permanent(&mut state, ALICE, WOLF);
    permanent(&mut state, ALICE, WOLF);
    add_mana(&mut state, ALICE, ManaType::Green, 3);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: chord,
            ..Default::default()
        },
    )
    .unwrap();

    let kind = &state.pending_decision.as_ref().unwrap().kind;
    assert_eq!(*kind, DecisionKind::ChooseNumber { min: 0, max: 5 });
}
