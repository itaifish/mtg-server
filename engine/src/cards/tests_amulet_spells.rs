use super::tests_amulet_lands::{choose_named, paid};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, object, permanent, resolve,
    ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, check_state_and_triggers};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const FIRST: u32 = 0;
const SECOND: u32 = 1;
const BOB_SEAT: usize = 1;

fn cast_paying(
    state: &mut GameState,
    object_id: ObjectId,
    symbols: &[&[ManaType]],
    targets: Vec<SpellTarget>,
    x: u32,
) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(targets),
            payment: Some(paid(symbols)),
            x: Some(x),
            ..Default::default()
        },
    )
    .unwrap();
}

/// Starts Alice's next upkeep, which a delayed trigger of her turn waits for.
fn start_next_upkeep(state: &mut GameState) {
    state.phase = Phase::Beginning(BeginningStep::Untap);
    state.advance_phase();
    check_state_and_triggers(state);
}

#[test]
fn scapeshift_sacrifices_the_chosen_lands_and_finds_that_many() {
    let mut state = game();
    let forests: Vec<ObjectId> = (0..4)
        .map(|_| permanent(&mut state, ALICE, "Forest"))
        .collect();
    let found = in_library(&mut state, ALICE, &["Urza's Saga", "Vesuva", "Gruul Turf"]);
    let scapeshift = in_hand(&mut state, ALICE, "Scapeshift");
    add_mana(&mut state, ALICE, ManaType::Green, 4);
    let two = [ManaType::Green, ManaType::Green];
    let green = [ManaType::Green];

    cast_paying(&mut state, scapeshift, &[&two, &green, &green], vec![], 0);
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![FIRST, SECOND]),
    );
    choose_named(&mut state, ALICE, "Urza's Saga");
    choose_named(&mut state, ALICE, "Vesuva");
    while state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));
    }

    assert!(!state.battlefield.contains(&forests[0]));
    assert!(!state.battlefield.contains(&forests[1]));
    assert!(state.battlefield.contains(&forests[2]));
    assert!(state.battlefield.contains(&found[0]));
    assert!(state.battlefield.contains(&found[1]));
    assert!(!state.battlefield.contains(&found[2]));
    assert!(graveyard(&state, ALICE).contains(&scapeshift));
}

#[test]
fn summoners_pact_finds_a_green_creature_and_its_controller_loses_without_paying() {
    let mut state = game();
    let titan = in_library(&mut state, ALICE, &["Primeval Titan", "Amulet of Vigor"])[0];
    let pact = in_hand(&mut state, ALICE, "Summoner's Pact");

    cast(&mut state, ALICE, pact, vec![]).unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Primeval Titan");
    assert!(hand(&state, ALICE).contains(&titan));

    start_next_upkeep(&mut state);
    resolve(&mut state);
    check_state_and_triggers(&mut state);

    assert!(state.get_player(ALICE).unwrap().has_lost);
}

#[test]
fn summoners_pact_is_paid_in_the_next_upkeep_and_the_game_goes_on() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Primeval Titan"]);
    let pact = in_hand(&mut state, ALICE, "Summoner's Pact");
    for _ in 0..4 {
        permanent(&mut state, ALICE, "Forest");
    }
    cast(&mut state, ALICE, pact, vec![]).unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Primeval Titan");

    start_next_upkeep(&mut state);
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    check_state_and_triggers(&mut state);

    assert!(!state.get_player(ALICE).unwrap().has_lost);
}

#[test]
fn green_suns_zenith_puts_a_creature_up_to_x_onto_the_battlefield_and_shuffles_itself_in() {
    let mut state = game();
    let library = in_library(
        &mut state,
        ALICE,
        &["Primeval Titan", "Dryad Arbor", "Arboreal Grazer"],
    );
    let zenith = in_hand(&mut state, ALICE, "Green Sun's Zenith");
    add_mana(&mut state, ALICE, ManaType::Green, 2);
    let green = [ManaType::Green];

    cast_paying(&mut state, zenith, &[&green, &green], vec![], 1);
    resolve(&mut state);
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("the search asks for a card");
    };
    assert!(!options.contains(&"Primeval Titan".to_string()));
    choose_named(&mut state, ALICE, "Dryad Arbor");

    assert!(state.battlefield.contains(&library[1]));
    assert!(state.player_zones[ALICE].library.contains(&zenith));
    assert!(!graveyard(&state, ALICE).contains(&zenith));
}

#[test]
fn force_of_vigor_destroys_two_artifacts_or_enchantments_for_a_pitched_green_card() {
    let mut state = game();
    let amulet = permanent(&mut state, ALICE, "Amulet of Vigor");
    let spelunking = permanent(&mut state, ALICE, "Spelunking");
    let force = in_hand(&mut state, BOB, "Force of Vigor");
    let pitched = in_hand(&mut state, BOB, "Arboreal Grazer");
    state.priority_index = BOB_SEAT;

    cast_spell_with(
        &mut state,
        BOB,
        CastRequest {
            object_id: force,
            targets: Some(vec![object(amulet), object(spelunking)]),
            way: Some(CastWay::Alternative(0)),
            cost_objects: Some(vec![pitched]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&amulet));
    assert!(graveyard(&state, ALICE).contains(&spelunking));
    assert!(state.exile.contains(&pitched));
}

#[test]
fn boil_destroys_every_island() {
    let mut state = game();
    let island = permanent(&mut state, BOB, "Island");
    let forest = permanent(&mut state, BOB, "Forest");
    let boil = in_hand(&mut state, ALICE, "Boil");
    add_mana(&mut state, ALICE, ManaType::Red, 4);
    let three = [ManaType::Red; 3];
    let red = [ManaType::Red];

    cast_paying(&mut state, boil, &[&three, &red], vec![], 0);
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&island));
    assert!(state.battlefield.contains(&forest));
}

#[test]
fn firespout_hits_creatures_by_the_colors_of_mana_spent() {
    for (paid_with, grounded_dies) in [(ManaType::Red, true), (ManaType::Green, false)] {
        let mut state = game();
        let grazer = permanent(&mut state, BOB, "Arboreal Grazer");
        let firespout = in_hand(&mut state, ALICE, "Firespout");
        add_mana(&mut state, ALICE, paid_with, 3);
        let two = [paid_with, paid_with];
        let hybrid = [paid_with];

        cast_paying(&mut state, firespout, &[&two, &hybrid], vec![], 0);
        resolve(&mut state);

        assert_eq!(
            graveyard(&state, BOB).contains(&grazer),
            grounded_dies,
            "{paid_with:?}"
        );
    }
}
