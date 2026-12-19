use super::tests_support::{add_mana, cast, game, in_hand, permanent, resolve, ALICE, BOB};
use crate::engine::actions::activate_mana_ability;
use crate::engine::actions::pregame::begin_with_opening_hand_permanent;
use crate::game::ability::BASIC_LAND_TYPES;
use crate::game::card::ObjectId;
use crate::game::mana::{Color, ManaType};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::state::{GameState, GameStatus};

const GUILDPACT: &str = "Leyline of the Guildpact";
const EVERY_BASIC_TYPE: u32 = 5;
const ALL_COLORS: usize = 5;
const GUILDPACT_MANA: u32 = 4;
/// CR 305.6: a land has one mana ability for each of its basic land types,
/// in the order of its subtypes. A Plains keeps its printed type first and
/// gains Island next, so its second ability adds blue.
const ISLAND_ABILITY: usize = 1;

fn before_first_turn(state: &mut GameState) {
    state.status = GameStatus::InProgress;
    state.turn_number = 1;
    state.phase = Phase::Beginning(BeginningStep::Untap);
    for player in &mut state.players {
        player.pregame.has_kept = true;
        player.pregame.opening_hand = state
            .player_zones
            .get(&player.id)
            .map(|zones| zones.hand.clone())
            .unwrap_or_default();
    }
}

fn colors(state: &GameState, object_id: ObjectId) -> Vec<Color> {
    state.effective_card(object_id).unwrap().colors
}

fn basic_types(state: &GameState, object_id: ObjectId) -> usize {
    let card = state.effective_card(object_id).unwrap();
    BASIC_LAND_TYPES
        .iter()
        .filter(|land_type| card.subtypes.iter().any(|subtype| subtype == *land_type))
        .count()
}

// CR 103.6a
#[test]
fn leyline_of_the_guildpact_can_begin_the_game_on_the_battlefield() {
    let mut state = game();
    let leyline = in_hand(&mut state, ALICE, GUILDPACT);
    before_first_turn(&mut state);

    begin_with_opening_hand_permanent(&mut state, ALICE, leyline).unwrap();

    assert!(state.battlefield.contains(&leyline));
}

// CR 107.4e: each hybrid symbol is paid with either of its colors. The
// cost is {G/W}{G/U}{B/G}{R/G}.
#[test]
fn leyline_of_the_guildpact_is_cast_with_the_other_color_of_each_hybrid_symbol() {
    let mut state = game();
    let leyline = in_hand(&mut state, ALICE, GUILDPACT);
    for mana in [ManaType::White, ManaType::Blue, ManaType::Black] {
        add_mana(&mut state, ALICE, mana, 1);
    }
    assert!(cast(&mut state, ALICE, leyline, vec![]).is_err());
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, leyline, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.battlefield.contains(&leyline));
}

#[test]
fn leyline_of_the_guildpact_is_cast_for_four_green_and_not_for_four_white() {
    let mut state = game();
    let leyline = in_hand(&mut state, ALICE, GUILDPACT);
    add_mana(&mut state, ALICE, ManaType::White, GUILDPACT_MANA);
    assert!(cast(&mut state, ALICE, leyline, vec![]).is_err());
    add_mana(&mut state, ALICE, ManaType::Green, GUILDPACT_MANA);

    cast(&mut state, ALICE, leyline, vec![]).unwrap();
}

// CR 202.2: the hybrid symbols give the card all five colors.
#[test]
fn leyline_of_the_guildpact_is_all_five_colors_in_every_zone() {
    let mut state = game();
    let leyline = in_hand(&mut state, ALICE, GUILDPACT);
    assert_eq!(colors(&state, leyline).len(), ALL_COLORS);
}

// CR 613.1d, 305.6
#[test]
fn lands_you_control_are_every_basic_land_type_and_keep_their_other_types() {
    let mut state = game();
    let plains = permanent(&mut state, ALICE, "Plains");
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    let other = permanent(&mut state, BOB, "Plains");
    assert_eq!(state.domain_count(ALICE), 1);
    permanent(&mut state, ALICE, GUILDPACT);

    assert_eq!(basic_types(&state, plains), BASIC_LAND_TYPES.len());
    assert_eq!(basic_types(&state, tower), BASIC_LAND_TYPES.len());
    let tower_types = state.effective_card(tower).unwrap().subtypes;
    assert!(tower_types.iter().any(|subtype| subtype == "Tower"));
    assert_eq!(basic_types(&state, other), 1);
    assert_eq!(state.domain_count(ALICE), EVERY_BASIC_TYPE);
    assert_eq!(state.domain_count(BOB), 1);
}

#[test]
fn a_plains_under_the_leyline_taps_for_blue() {
    let mut state = game();
    let plains = permanent(&mut state, ALICE, "Plains");
    assert!(activate_mana_ability(&mut state, ALICE, plains, ISLAND_ABILITY).is_err());
    permanent(&mut state, ALICE, GUILDPACT);

    activate_mana_ability(&mut state, ALICE, plains, ISLAND_ABILITY).unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Blue), 1);
}

// CR 613.1e
#[test]
fn each_nonland_permanent_you_control_is_all_colors() {
    let mut state = game();
    let leyline = permanent(&mut state, ALICE, GUILDPACT);
    let scion = permanent(&mut state, ALICE, "Scion of Draco");
    let ragavan = permanent(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    let plains = permanent(&mut state, ALICE, "Plains");
    let other = permanent(&mut state, BOB, "Ragavan, Nimble Pilferer");

    for object_id in [leyline, scion, ragavan] {
        assert_eq!(colors(&state, object_id).len(), ALL_COLORS);
    }
    assert!(colors(&state, plains).is_empty());
    assert_eq!(colors(&state, other), vec![Color::Red]);
}

#[test]
fn a_card_in_hand_keeps_its_printed_colors_under_the_leyline() {
    let mut state = game();
    permanent(&mut state, ALICE, GUILDPACT);
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    assert_eq!(colors(&state, ragavan), vec![Color::Red]);
}

// CR 613.7: both effects apply in layer 4 in timestamp order. Blood Moon
// first makes the land a Mountain, and the Leyline then adds the other
// types.
#[test]
fn a_leyline_that_came_after_blood_moon_adds_every_type_to_a_nonbasic_land() {
    let mut state = game();
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    permanent(&mut state, BOB, "Blood Moon");
    permanent(&mut state, ALICE, GUILDPACT);

    assert_eq!(basic_types(&state, tower), BASIC_LAND_TYPES.len());
    assert_eq!(state.domain_count(ALICE), EVERY_BASIC_TYPE);
}

// CR 613.7, 305.7: Blood Moon came last, so it replaces the land types the
// Leyline added.
#[test]
fn a_blood_moon_that_came_after_the_leyline_leaves_a_nonbasic_land_a_mountain() {
    let mut state = game();
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    permanent(&mut state, ALICE, GUILDPACT);
    permanent(&mut state, BOB, "Blood Moon");

    assert_eq!(basic_types(&state, tower), 1);
    assert_eq!(state.domain_count(ALICE), 1);
}
