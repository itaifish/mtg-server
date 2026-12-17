use super::tests_affinity_support::{option_index, paid, resolve_all};
use super::tests_allosaurus_support::{
    choose_objects, offered, offered_names, start_next_upkeep, BEARS, FOREST,
};
use super::tests_ponza_support::{bob_has_priority, bobs_turn, is_on_battlefield, zone_of};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, in_graveyard, in_hand, in_library, life, object,
    permanent, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::pregame::{
    begin_with_opening_hand_permanent, revealable_opening_hand_cards,
};
use crate::engine::actions::{activate_ability, activate_mana_ability, check_state_and_triggers};
use crate::game::ability::LUCK_COUNTER;
use crate::game::card::ObjectId;
use crate::game::counter::CounterType;
use crate::game::effect::allosaurus::FACE_DOWN_NAME;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{DecisionAnswer, GameState, GameStatus};
use crate::game::zone::ZoneType;

const NORN: &str = "Elesh Norn, Grand Cenobite";
const OCULUS: &str = "Abhorrent Oculus";
const CAVERNS: &str = "Gemstone Caverns";
const FANATIC: &str = "Fanatic of Rhonas";
const TEST_OF_COURAGE: &str = "Test of Courage";
const ALTER_THE_PAST: &str = "Alter the Past";
const OBLITERATE: &str = "Obliterate the Transwarp Network";
const BOLT: &str = "Lightning Bolt";
const TITAN: &str = "Primeval Titan";
const WURM: &str = "Craw Wurm";
const SMALL_ARTIFACT: &str = "Chalice of the Void";
const LARGE_ARTIFACT: &str = "Sundering Titan";
const STARTING_LIFE: i32 = 20;
const NORN_BONUS: i32 = 2;
const BEARS_SIZE: i32 = 2;
const WURM_POWER: i32 = 6;
const WURM_TOUGHNESS: i32 = 4;
const OCULUS_EXILED: usize = 6;
const OCULUS_GENERIC: u32 = 2;
const ONE_MANA: u32 = 1;
const FACE_DOWN_SIZE: i32 = 2;
const TURN_FACE_UP: usize = 0;
const TITAN_MANA: u32 = 6;
const TITAN_GENERIC: u32 = 4;
const COLORLESS_ABILITY: usize = 0;
const WHITE_ABILITY: usize = 1;
const GREEN_ABILITY: usize = 0;
const FEROCIOUS_ABILITY: usize = 1;
const FEROCIOUS_MANA: u32 = 4;
const ETERNALIZE: usize = 0;
const ETERNALIZE_MANA: u32 = 4;
const ETERNALIZE_GENERIC: u32 = 2;
const ETERNALIZED_SIZE: i32 = 4;
const ALTER_LIFE: i32 = 2;

fn before_first_turn(state: &mut GameState) {
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.phase = Phase::Beginning(BeginningStep::Untap);
    state.starting_turn_order = vec![ALICE.into(), BOB.into()];
    for player in &mut state.players {
        player.pregame.has_kept = true;
        player.pregame.opening_hand = state
            .player_zones
            .get(&player.id)
            .map(|zones| zones.hand.clone())
            .unwrap_or_default();
    }
}

fn manifested(state: &GameState) -> ObjectId {
    state
        .battlefield
        .iter()
        .copied()
        .find(|object_id| state.objects[object_id].definition.name == FACE_DOWN_NAME)
        .expect("a face-down permanent")
}

fn pool(state: &GameState, player_id: &str, mana_type: ManaType) -> u32 {
    state
        .get_player(player_id)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

#[test]
fn elesh_norn_pumps_its_controllers_other_creatures_and_shrinks_the_opponents() {
    let mut state = game();
    let norn = permanent(&mut state, ALICE, NORN);
    let mine = permanent(&mut state, ALICE, BEARS);
    let wurm = permanent(&mut state, BOB, WURM);
    let bears = permanent(&mut state, BOB, BEARS);
    check_state_and_triggers(&mut state);

    let pumped = BEARS_SIZE + NORN_BONUS;
    assert_eq!(power_toughness(&state, mine), (pumped, pumped));
    assert_eq!(
        power_toughness(&state, wurm),
        (WURM_POWER - NORN_BONUS, WURM_TOUGHNESS - NORN_BONUS)
    );
    assert_eq!(graveyard(&state, BOB), [bears]);
    assert!(is_on_battlefield(&state, norn));
}

#[test]
fn abhorrent_oculus_needs_six_other_cards_in_the_graveyard_and_exiles_them() {
    let mut state = game();
    let oculus = in_hand(&mut state, ALICE, OCULUS);
    let exiled: Vec<ObjectId> = (0..OCULUS_EXILED - 1)
        .map(|_| in_graveyard(&mut state, ALICE, BOLT))
        .collect();
    add_mana(&mut state, ALICE, ManaType::Blue, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, OCULUS_GENERIC);
    assert!(cast(&mut state, ALICE, oculus, vec![]).is_err());

    let sixth = in_graveyard(&mut state, ALICE, BOLT);
    cast(&mut state, ALICE, oculus, vec![]).unwrap();
    if state.pending_decision.is_some() {
        let mut all = exiled.clone();
        all.push(sixth);
        choose_objects(&mut state, ALICE, &all);
    }
    resolve(&mut state);

    assert!(is_on_battlefield(&state, oculus));
    assert!(graveyard(&state, ALICE).is_empty());
    assert_eq!(zone_of(&state, sixth), Some(ZoneType::Exile));
}

#[test]
fn abhorrent_oculus_manifests_dread_in_each_opponents_upkeep() {
    let mut state = game();
    permanent(&mut state, ALICE, OCULUS);
    let looked = in_library(&mut state, ALICE, &[BOLT, TITAN]);
    bobs_turn(&mut state);

    start_next_upkeep(&mut state);
    resolve(&mut state);
    assert_eq!(offered(&state), [looked[1], looked[0]]);
    choose_objects(&mut state, ALICE, &[looked[1]]);

    let titan = manifested(&state);
    assert_eq!(zone_of(&state, looked[1]), None);
    assert_eq!(state.objects[&titan].controller(), ALICE);
    assert_eq!(state.objects[&titan].definition.name, FACE_DOWN_NAME);
    assert_eq!(
        power_toughness(&state, titan),
        (FACE_DOWN_SIZE, FACE_DOWN_SIZE)
    );
    assert_eq!(graveyard(&state, ALICE), [looked[0]]);
}

#[test]
fn a_manifested_creature_card_turns_face_up_for_its_mana_cost() {
    let mut state = game();
    permanent(&mut state, ALICE, OCULUS);
    let titan = in_library(&mut state, ALICE, &[BOLT, TITAN])[1];
    bobs_turn(&mut state);
    start_next_upkeep(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[titan]);
    let titan = manifested(&state);

    state.priority_index = 0;
    add_mana(&mut state, ALICE, ManaType::Green, TITAN_MANA);
    let payment = [
        paid(ManaType::Green, TITAN_GENERIC),
        paid(ManaType::Green, ONE_MANA),
        paid(ManaType::Green, ONE_MANA),
    ];
    activate_ability(&mut state, ALICE, titan, TURN_FACE_UP, vec![], &payment).unwrap();

    assert_eq!(state.objects[&titan].definition.name, TITAN);
    assert!(
        state.stack.is_empty(),
        "turning face up is a special action"
    );
}

#[test]
fn a_manifested_card_returns_face_up_when_it_leaves_the_battlefield() {
    let mut state = game();
    permanent(&mut state, ALICE, OCULUS);
    let looked = in_library(&mut state, ALICE, &[BOLT, TITAN]);
    bobs_turn(&mut state);
    start_next_upkeep(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[looked[0]]);

    let bolt = manifested(&state);
    assert!(state.objects[&bolt]
        .definition
        .abilities
        .activated_in(ZoneType::Battlefield)
        .is_empty());
    state.destroy(bolt);

    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Graveyard));
    assert_eq!(state.objects[&bolt].definition.name, BOLT);
}

#[test]
fn gemstone_caverns_begins_on_the_battlefield_only_for_the_player_who_goes_second() {
    let mut state = game();
    let alices = in_hand(&mut state, ALICE, CAVERNS);
    let bobs = in_hand(&mut state, BOB, CAVERNS);
    let exiled = in_hand(&mut state, BOB, FOREST);
    before_first_turn(&mut state);

    assert!(revealable_opening_hand_cards(&state, ALICE).is_empty());
    assert!(begin_with_opening_hand_permanent(&mut state, ALICE, alices).is_err());

    begin_with_opening_hand_permanent(&mut state, BOB, bobs).unwrap();
    choose_objects(&mut state, BOB, &[exiled]);

    assert!(is_on_battlefield(&state, bobs));
    let luck = CounterType::Named(LUCK_COUNTER.into());
    assert_eq!(state.objects[&bobs].counter_count(&luck), 1);
    assert_eq!(zone_of(&state, exiled), Some(ZoneType::Exile));
}

#[test]
fn gemstone_caverns_taps_for_any_color_only_with_a_luck_counter() {
    let mut state = game();
    let lucky = permanent(&mut state, ALICE, CAVERNS);
    state.put_counters(lucky, CounterType::Named(LUCK_COUNTER.into()), 1);
    let plain = permanent(&mut state, BOB, CAVERNS);

    assert!(activate_mana_ability(&mut state, ALICE, lucky, COLORLESS_ABILITY).is_err());
    activate_mana_ability(&mut state, ALICE, lucky, WHITE_ABILITY).unwrap();
    bob_has_priority(&mut state);
    assert!(activate_mana_ability(&mut state, BOB, plain, WHITE_ABILITY).is_err());
    activate_mana_ability(&mut state, BOB, plain, COLORLESS_ABILITY).unwrap();

    assert_eq!(pool(&state, ALICE, ManaType::White), ONE_MANA);
    assert_eq!(pool(&state, BOB, ManaType::Colorless), ONE_MANA);
}

#[test]
fn fanatic_of_rhonas_adds_four_green_only_with_a_ferocious_creature() {
    let mut state = game();
    let fanatic = permanent(&mut state, ALICE, FANATIC);
    assert!(activate_mana_ability(&mut state, ALICE, fanatic, FEROCIOUS_ABILITY).is_err());
    activate_mana_ability(&mut state, ALICE, fanatic, GREEN_ABILITY).unwrap();
    assert_eq!(pool(&state, ALICE, ManaType::Green), ONE_MANA);

    let other = permanent(&mut state, ALICE, FANATIC);
    permanent(&mut state, ALICE, WURM);
    activate_mana_ability(&mut state, ALICE, other, FEROCIOUS_ABILITY).unwrap();

    assert_eq!(
        pool(&state, ALICE, ManaType::Green),
        ONE_MANA + FEROCIOUS_MANA
    );
}

#[test]
fn fanatic_of_rhonas_eternalizes_into_a_four_four_black_zombie() {
    let mut state = game();
    let fanatic = in_graveyard(&mut state, ALICE, FANATIC);
    add_mana(&mut state, ALICE, ManaType::Green, ETERNALIZE_MANA);

    let payment = [
        paid(ManaType::Green, ETERNALIZE_GENERIC),
        paid(ManaType::Green, ONE_MANA),
        paid(ManaType::Green, ONE_MANA),
    ];
    activate_ability(&mut state, ALICE, fanatic, ETERNALIZE, vec![], &payment).unwrap();
    resolve(&mut state);

    let tokens = tokens_named(&state, FANATIC);
    assert_eq!(tokens.len(), 1);
    assert_eq!(
        power_toughness(&state, tokens[0]),
        (ETERNALIZED_SIZE, ETERNALIZED_SIZE)
    );
    let zombie = state.effective_card(tokens[0]).unwrap();
    assert!(zombie.subtypes.contains(&"Zombie".to_string()));
    assert_eq!(zone_of(&state, fanatic), Some(ZoneType::Exile));
}

fn cast_test_of_courage(state: &mut GameState, mode: &str, target: ObjectId) -> ObjectId {
    let test = in_hand(state, ALICE, TEST_OF_COURAGE);
    add_mana(state, ALICE, ManaType::Green, ONE_MANA);
    cast(state, ALICE, test, vec![]).unwrap();
    let index = option_index(state, mode);
    answer(state, ALICE, DecisionAnswer::Modes(vec![index]));
    answer(state, ALICE, DecisionAnswer::Objects(vec![object(target)]));
    test
}

#[test]
fn test_of_courage_exiles_a_graveyard_card_and_gains_two_life() {
    let mut state = game();
    let bolt = in_graveyard(&mut state, BOB, BOLT);

    cast_test_of_courage(&mut state, ALTER_THE_PAST, bolt);
    resolve_all(&mut state);

    assert_eq!(zone_of(&state, bolt), Some(ZoneType::Exile));
    assert_eq!(life(&state, ALICE), STARTING_LIFE + ALTER_LIFE);
}

#[test]
fn test_of_courage_destroys_an_artifact_with_mana_value_three_or_less() {
    let mut state = game();
    let chalice = permanent(&mut state, BOB, SMALL_ARTIFACT);
    let titan = permanent(&mut state, BOB, LARGE_ARTIFACT);

    cast_test_of_courage(&mut state, OBLITERATE, chalice);
    resolve_all(&mut state);
    assert_eq!(graveyard(&state, BOB), [chalice]);

    let test = in_hand(&mut state, ALICE, TEST_OF_COURAGE);
    add_mana(&mut state, ALICE, ManaType::Green, ONE_MANA);
    in_graveyard(&mut state, BOB, BOLT);
    cast(&mut state, ALICE, test, vec![]).unwrap();
    let modes = offered_names(&state);
    assert_eq!(modes, [ALTER_THE_PAST], "nothing small enough to destroy");
    assert!(is_on_battlefield(&state, titan));
}
