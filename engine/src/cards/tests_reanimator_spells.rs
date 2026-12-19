use super::tests_control_support::{choose_objects, legal_objects, library};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, go_to_end_step, graveyard, hand, in_graveyard, in_hand,
    in_library, life, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, ActionError};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const FLASHBACK: CastWay = CastWay::Alternative(0);
const STARTING_LIFE: i32 = 20;
const MENDING_LIFE: i32 = 2;

fn in_exile(state: &GameState, object_id: ObjectId) -> bool {
    state.exile.contains(&object_id)
}

fn on_battlefield(state: &GameState, object_id: ObjectId) -> bool {
    state.battlefield.contains(&object_id)
}

#[test]
fn faithful_mending_gains_two_draws_two_and_discards_two_then_flashes_back_into_exile() {
    let mut state = game();
    let mending = in_hand(&mut state, ALICE, "Faithful Mending");
    let kept = in_hand(&mut state, ALICE, "Plains");
    let drawn = in_library(&mut state, ALICE, &["Griselbrand", "Atraxa, Grand Unifier"]);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    cast(&mut state, ALICE, mending, vec![]).unwrap();
    resolve(&mut state);
    assert_eq!(legal_objects(&state).len(), drawn.len() + 1);
    choose_objects(&mut state, ALICE, &drawn);
    assert!(hand(&state, ALICE).contains(&kept));

    assert_eq!(life(&state, ALICE), STARTING_LIFE + MENDING_LIFE);
    for card in &drawn {
        assert!(graveyard(&state, ALICE).contains(card));
    }
    assert!(graveyard(&state, ALICE).contains(&mending));

    in_library(&mut state, ALICE, &["Plains", "Island"]);
    add_mana(&mut state, ALICE, ManaType::White, 2);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: mending,
            targets: Some(vec![]),
            way: Some(FLASHBACK),
            ..Default::default()
        },
    )
    .unwrap();
    settle(&mut state);
    assert!(in_exile(&state, mending));
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2 * MENDING_LIFE);
}

#[test]
fn otherworldly_gaze_surveils_three_and_flashes_back_for_one_and_blue() {
    let mut state = game();
    let gaze = in_hand(&mut state, ALICE, "Otherworldly Gaze");
    let top = in_library(&mut state, ALICE, &["Griselbrand", "Plains", "Island"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    cast(&mut state, ALICE, gaze, vec![]).unwrap();
    resolve(&mut state);
    for binned in [true, false, false] {
        answer(&mut state, ALICE, DecisionAnswer::YesNo(binned));
    }
    settle(&mut state);
    let surveiled = top
        .iter()
        .filter(|card| graveyard(&state, ALICE).contains(card));
    assert_eq!(surveiled.count(), 1);
    assert_eq!(library(&state, ALICE).len(), top.len() - 1);
    assert!(graveyard(&state, ALICE).contains(&gaze));

    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: gaze,
            targets: Some(vec![]),
            way: Some(FLASHBACK),
            ..Default::default()
        },
    )
    .unwrap();
    settle(&mut state);
    assert!(in_exile(&state, gaze));
}

#[test]
fn goryos_vengeance_returns_a_legendary_creature_with_haste_and_exiles_it_at_the_end_step() {
    let mut state = game();
    let griselbrand = in_graveyard(&mut state, ALICE, "Griselbrand");
    let goryos = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    settle(&mut state);

    assert!(on_battlefield(&state, griselbrand));
    assert!(state.has_effective_keyword(griselbrand, &Keyword::Haste));
    go_to_end_step(&mut state);
    settle(&mut state);
    assert!(in_exile(&state, griselbrand));
}

#[test]
fn goryos_vengeance_cannot_target_a_creature_that_is_not_legendary() {
    let mut state = game();
    let archaeologist = in_graveyard(&mut state, ALICE, "Fallaji Archaeologist");
    let goryos = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    assert!(cast(&mut state, ALICE, goryos, vec![object(archaeologist)]).is_err());
}

#[test]
fn goryos_vengeance_cannot_target_a_card_in_an_opponents_graveyard() {
    let mut state = game();
    let theirs = in_graveyard(&mut state, BOB, "Griselbrand");
    let goryos = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    assert!(cast(&mut state, ALICE, goryos, vec![object(theirs)]).is_err());
}

/// CR 400.7: a creature blinked after it returns is a new object, so the
/// delayed exile leaves it alone.
#[test]
fn a_returned_creature_that_is_blinked_stays_past_the_end_step() {
    let mut state = game();
    let atraxa = in_graveyard(&mut state, ALICE, "Atraxa, Grand Unifier");
    let goryos = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    add_mana(&mut state, ALICE, ManaType::Black, 2);
    cast(&mut state, ALICE, goryos, vec![object(atraxa)]).unwrap();
    settle(&mut state);
    assert!(on_battlefield(&state, atraxa));

    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, ephemerate, vec![object(atraxa)]).unwrap();
    settle(&mut state);
    assert!(on_battlefield(&state, atraxa));
    assert!(!state.has_effective_keyword(atraxa, &Keyword::Haste));

    go_to_end_step(&mut state);
    settle(&mut state);
    assert!(on_battlefield(&state, atraxa));
}

/// CR 601.2b, 601.2c: a spliced Goryo's Vengeance asks for its target after
/// the splice choice, and both creatures return.
#[test]
fn a_spliced_goryos_vengeance_asks_for_its_target_and_returns_a_second_creature() {
    let mut state = game();
    let griselbrand = in_graveyard(&mut state, ALICE, "Griselbrand");
    let atraxa = in_graveyard(&mut state, ALICE, "Atraxa, Grand Unifier");
    let goryos = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    let spliced = in_hand(&mut state, ALICE, "Goryo's Vengeance");
    add_mana(&mut state, ALICE, ManaType::Black, 5);
    cast(&mut state, ALICE, goryos, vec![object(griselbrand)]).unwrap();
    assert_eq!(legal_objects(&state), vec![spliced]);
    choose_objects(&mut state, ALICE, &[spliced]);
    assert!(legal_objects(&state).contains(&atraxa));
    choose_objects(&mut state, ALICE, &[atraxa]);
    assert!(hand(&state, ALICE).contains(&spliced));
    settle(&mut state);

    assert!(on_battlefield(&state, griselbrand));
    assert!(on_battlefield(&state, atraxa));
}

#[test]
fn march_of_otherworldly_light_exiles_a_permanent_with_mana_value_at_most_x() {
    let mut state = game();
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    let march = in_hand(&mut state, ALICE, "March of Otherworldly Light");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: march,
            targets: Some(vec![object(frog)]),
            x: Some(2),
            ..Default::default()
        },
    )
    .unwrap();
    settle(&mut state);
    assert!(in_exile(&state, frog));
}

#[test]
fn march_of_otherworldly_light_cannot_target_a_permanent_above_x() {
    let mut state = game();
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    let march = in_hand(&mut state, ALICE, "March of Otherworldly Light");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    let cast = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: march,
            targets: Some(vec![object(frog)]),
            x: Some(1),
            ..Default::default()
        },
    );
    assert!(cast.is_err());
}

fn cast_march(
    state: &mut GameState,
    target: ObjectId,
    x: u32,
    exiled: Option<Vec<ObjectId>>,
) -> Result<(), ActionError> {
    let march = in_hand(state, ALICE, "March of Otherworldly Light");
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: march,
            targets: Some(vec![object(target)]),
            x: Some(x),
            cost_objects: exiled,
            ..Default::default()
        },
    )
    .map(|_| ())
}

/// CR 601.2f: each exiled white card takes {2} off the total cost, so
/// X=2 costs only {W} with one card exiled.
#[test]
fn march_of_otherworldly_light_costs_two_less_for_each_white_card_exiled_from_the_hand() {
    let mut state = game();
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast_march(&mut state, frog, 2, Some(vec![solitude])).unwrap();
    assert!(in_exile(&state, solitude));
    settle(&mut state);
    assert!(in_exile(&state, frog));
}

#[test]
fn march_of_otherworldly_light_cannot_exile_a_card_that_is_not_white() {
    let mut state = game();
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    let thoughtseize = in_hand(&mut state, ALICE, "Thoughtseize");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    assert!(cast_march(&mut state, frog, 2, Some(vec![thoughtseize])).is_err());
}

#[test]
fn march_of_otherworldly_light_asks_which_white_cards_to_exile_and_accepts_none() {
    let mut state = game();
    let frog = permanent(&mut state, BOB, "Psychic Frog");
    let ephemerate = in_hand(&mut state, ALICE, "Ephemerate");
    add_mana(&mut state, ALICE, ManaType::White, 3);
    cast_march(&mut state, frog, 2, None).unwrap();
    assert_eq!(legal_objects(&state), vec![ephemerate]);
    choose_objects(&mut state, ALICE, &[]);
    settle(&mut state);
    assert!(in_exile(&state, frog));
    assert!(hand(&state, ALICE).contains(&ephemerate));
}
