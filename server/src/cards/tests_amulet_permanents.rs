use super::tests_amulet_lands::{choose_named, paid};
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_graveyard, in_hand, in_library, life, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::{
    activate_ability, cast_spell_with, check_state_and_triggers, play_land,
};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const CAVE_LIFE: i32 = 4;
const EXILE_ONE: usize = 0;
const EXILE_ALL: usize = 1;

fn cast_spelunking(state: &mut GameState) -> ObjectId {
    let spelunking = in_hand(state, ALICE, "Spelunking");
    add_mana(state, ALICE, ManaType::Green, 3);
    let two = [ManaType::Green, ManaType::Green];
    let green = [ManaType::Green];
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: spelunking,
            targets: Some(vec![]),
            payment: Some(paid(&[&two, &green])),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    resolve(state);
    spelunking
}

#[test]
fn spelunking_draws_puts_a_cave_untapped_and_gains_four_life() {
    let mut state = game();
    let drawn = in_library(&mut state, ALICE, &["Forest"])[0];
    let deeps = in_hand(&mut state, ALICE, "Echoing Deeps");
    let before = life(&state, ALICE);

    cast_spelunking(&mut state);
    choose_named(&mut state, ALICE, "Echoing Deeps");

    assert!(hand(&state, ALICE).contains(&drawn));
    assert!(state.battlefield.contains(&deeps));
    assert!(!state.objects[&deeps].tapped);
    assert_eq!(life(&state, ALICE), before + CAVE_LIFE);
}

#[test]
fn spelunking_makes_lands_enter_untapped_even_when_they_say_tapped() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Forest"]);
    cast_spelunking(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));
    let forest = permanent(&mut state, ALICE, "Forest");
    let turf = in_hand(&mut state, ALICE, "Gruul Turf");

    play_land(&mut state, ALICE, turf).unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");

    assert!(!state.objects[&turf].tapped);
    assert!(hand(&state, ALICE).contains(&forest));
}

/// Orders triggers, answers each choice with its first option, and
/// resolves the stack.
fn settle(state: &mut GameState) {
    loop {
        match state
            .pending_decision
            .as_ref()
            .map(|decision| decision.kind.clone())
        {
            Some(DecisionKind::OrderObjects { objects }) => {
                answer(state, ALICE, DecisionAnswer::Order(objects));
            }
            Some(_) => answer(state, ALICE, DecisionAnswer::Modes(vec![0])),
            None if state.stack.is_empty() => return,
            None => resolve(state),
        }
    }
}

#[test]
fn amulet_of_vigor_untaps_a_permanent_that_enters_tapped() {
    let mut state = game();
    permanent(&mut state, ALICE, "Amulet of Vigor");
    let vestige = in_hand(&mut state, ALICE, "Crumbling Vestige");

    play_land(&mut state, ALICE, vestige).unwrap();
    settle(&mut state);

    assert!(!state.objects[&vestige].tapped);
}

#[test]
fn amulet_of_vigor_does_not_trigger_for_an_untapped_entry_or_an_opponents_land() {
    let mut state = game();
    permanent(&mut state, ALICE, "Amulet of Vigor");
    let forest = in_hand(&mut state, ALICE, "Forest");
    play_land(&mut state, ALICE, forest).unwrap();
    assert!(state.stack.is_empty());

    let bob_land = in_hand(&mut state, BOB, "Tolaria West");
    put_on_battlefield(&mut state, bob_land, true);
    check_state_and_triggers(&mut state);

    assert!(state.stack.is_empty());
    assert!(state.objects[&bob_land].tapped);
}

#[test]
fn genesis_device_fetches_a_basic_land_and_reshapes_lands_as_a_sorcery() {
    let mut state = game();
    let forest = in_library(&mut state, ALICE, &["Urza's Saga", "Forest"])[1];
    let device = in_hand(&mut state, ALICE, "Genesis Device");
    add_mana(&mut state, ALICE, ManaType::Green, 3);
    let two = [ManaType::Green, ManaType::Green];
    let green = [ManaType::Green];
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: device,
            targets: Some(vec![]),
            payment: Some(paid(&[&two, &green])),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");
    assert!(state.battlefield.contains(&forest));
    assert!(state.objects[&forest].tapped);

    let saga = state.player_zones[ALICE].library[0];
    add_mana(&mut state, ALICE, ManaType::Green, 5);
    let three = [ManaType::Green; 3];
    activate_ability(
        &mut state,
        ALICE,
        device,
        0,
        vec![],
        &paid(&[&three, &green, &green]),
    )
    .unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");
    choose_named(&mut state, ALICE, "Urza's Saga");

    assert!(state.battlefield.contains(&saga));
    assert!(graveyard(&state, ALICE).contains(&forest));
    assert!(graveyard(&state, ALICE).contains(&device));
}

#[test]
fn relic_of_progenitus_makes_a_player_exile_a_card_and_then_exiles_every_graveyard() {
    let mut state = game();
    let relic = permanent(&mut state, ALICE, "Relic of Progenitus");
    let first = in_graveyard(&mut state, BOB, "Scapeshift");
    let second = in_graveyard(&mut state, BOB, "Boil");
    let mine = in_graveyard(&mut state, ALICE, "Forest");
    in_library(&mut state, ALICE, &["Forest"]);

    activate_ability(&mut state, ALICE, relic, EXILE_ONE, vec![player(BOB)], &[]).unwrap();
    resolve(&mut state);
    choose_named(&mut state, BOB, "Scapeshift");
    assert!(state.exile.contains(&first));
    assert!(graveyard(&state, BOB).contains(&second));

    state.objects.get_mut(&relic).unwrap().tapped = false;
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    let green = [ManaType::Green];
    let hand_before = hand(&state, ALICE).len();
    activate_ability(
        &mut state,
        ALICE,
        relic,
        EXILE_ALL,
        vec![],
        &paid(&[&green]),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&second));
    assert!(state.exile.contains(&mine));
    assert!(state.exile.contains(&relic));
    assert_eq!(hand(&state, ALICE).len(), hand_before + 1);
}

#[test]
fn choke_keeps_islands_tapped_in_the_untap_step() {
    let mut state = game();
    permanent(&mut state, ALICE, "Choke");
    let island = permanent(&mut state, BOB, "Island");
    let forest = permanent(&mut state, BOB, "Forest");
    state.objects.get_mut(&island).unwrap().tapped = true;
    state.objects.get_mut(&forest).unwrap().tapped = true;

    state.advance_turn();

    assert_eq!(state.active_player().id, BOB);
    assert!(state.objects[&island].tapped);
    assert!(!state.objects[&forest].tapped);
}
