use super::tests_affinity_support::{cast_way, plus_one_counters};
use super::tests_allosaurus_support::{
    choose_objects, library_bottom, offered, offered_names, start_next_upkeep, BEARS, FOREST,
};
use super::tests_amulet_lands::choose_named;
use super::tests_ponza_support::{bob_has_priority, is_on_battlefield, is_tapped, zone_of};
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::check_state_and_triggers;
use crate::game::casting::CastWay;
use crate::game::mana::{Color, ManaType};
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const EVOLUTION: &str = "Eldritch Evolution";
const NEOFORM: &str = "Neoform";
const SHOAL: &str = "Nourishing Shoal";
const GENESIS: &str = "Planar Genesis";
const VEIL: &str = "Veil of Summer";
const PACT: &str = "Pact of Negation";
const BOLT: &str = "Lightning Bolt";
const PUSH: &str = "Fatal Push";
const COUNTERSPELL: &str = "Counterspell";
const TITAN: &str = "Primeval Titan";
const GRISELBRAND: &str = "Griselbrand";
const ELVES: &str = "Llanowar Elves";
const ENDURANCE: &str = "Endurance";
const STARTING_LIFE: i32 = 20;
const PITCH: CastWay = CastWay::Alternative(0);
const GRISELBRAND_MANA_VALUE: i32 = 8;
const TITAN_MANA_VALUE: i32 = 6;
const ONE_MANA: u32 = 1;
const SHOAL_X: u32 = 3;
const SHOAL_MANA: u32 = SHOAL_X + 2;
const EVOLUTION_MANA: u32 = 3;
const NEOFORM_GREEN: u32 = 1;
const NEOFORM_BLUE: u32 = 1;
const GENESIS_LOOK: usize = 4;
const BOTTOM_AFTER_GENESIS: usize = 3;
const PACT_MANA: u32 = 5;

fn green(state: &mut GameState, amount: u32) {
    add_mana(state, ALICE, ManaType::Green, amount);
}

#[test]
fn nourishing_shoal_cast_by_exiling_a_green_card_gains_that_cards_mana_value() {
    let mut state = game();
    let shoal = in_hand(&mut state, ALICE, SHOAL);
    let titan = in_hand(&mut state, ALICE, TITAN);

    cast_way(&mut state, ALICE, shoal, PITCH, vec![]);
    choose_objects(&mut state, ALICE, &[titan]);
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE + TITAN_MANA_VALUE);
    assert_eq!(zone_of(&state, titan), Some(ZoneType::Exile));
}

#[test]
fn nourishing_shoal_cast_for_its_mana_cost_gains_x() {
    let mut state = game();
    let shoal = in_hand(&mut state, ALICE, SHOAL);
    green(&mut state, SHOAL_MANA);

    cast_way(&mut state, ALICE, shoal, CastWay::Normal, vec![]);
    if state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Number(SHOAL_X));
    }
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE + SHOAL_X as i32);
}

#[test]
fn nourishing_shoal_offers_only_the_green_cards_in_the_hand() {
    let mut state = game();
    let shoal = in_hand(&mut state, ALICE, SHOAL);
    let titan = in_hand(&mut state, ALICE, TITAN);
    in_hand(&mut state, ALICE, GRISELBRAND);
    in_hand(&mut state, ALICE, BOLT);

    cast_way(&mut state, ALICE, shoal, PITCH, vec![]);

    assert_eq!(offered(&state), [titan]);
}

#[test]
fn eldritch_evolution_finds_a_creature_up_to_two_more_mana_value_and_exiles_itself() {
    let mut state = game();
    let evolution = in_hand(&mut state, ALICE, EVOLUTION);
    let elves = permanent(&mut state, ALICE, ELVES);
    let library = in_library(&mut state, ALICE, &[ENDURANCE, TITAN]);
    green(&mut state, EVOLUTION_MANA);

    cast(&mut state, ALICE, evolution, vec![]).unwrap();
    choose_objects(&mut state, ALICE, &[elves]);
    resolve(&mut state);

    assert!(!offered_names(&state).contains(&TITAN.to_string()));
    choose_named(&mut state, ALICE, ENDURANCE);
    while state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    }

    assert!(is_on_battlefield(&state, library[0]));
    assert_eq!(graveyard(&state, ALICE), [elves]);
    assert_eq!(zone_of(&state, evolution), Some(ZoneType::Exile));
}

#[test]
fn eldritch_evolution_cannot_be_cast_without_a_creature_to_sacrifice() {
    let mut state = game();
    let evolution = in_hand(&mut state, ALICE, EVOLUTION);
    green(&mut state, EVOLUTION_MANA);

    assert!(cast(&mut state, ALICE, evolution, vec![]).is_err());
    assert_eq!(hand(&state, ALICE), [evolution]);
}

#[test]
fn neoform_finds_a_creature_of_exactly_one_more_mana_value_with_a_counter() {
    let mut state = game();
    let neoform = in_hand(&mut state, ALICE, NEOFORM);
    let bears = permanent(&mut state, ALICE, BEARS);
    let library = in_library(&mut state, ALICE, &[ELVES, ENDURANCE, TITAN]);
    green(&mut state, NEOFORM_GREEN);
    add_mana(&mut state, ALICE, ManaType::Blue, NEOFORM_BLUE);

    cast(&mut state, ALICE, neoform, vec![]).unwrap();
    choose_objects(&mut state, ALICE, &[bears]);
    resolve(&mut state);

    let names = offered_names(&state);
    assert!(names.contains(&ENDURANCE.to_string()));
    assert!(!names.contains(&ELVES.to_string()));
    assert!(!names.contains(&TITAN.to_string()));
    choose_named(&mut state, ALICE, ENDURANCE);
    while state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    }

    let endurance = library[1];
    assert!(is_on_battlefield(&state, endurance));
    assert_eq!(plus_one_counters(&state, endurance), 1);
    assert!(graveyard(&state, ALICE).contains(&neoform));
}

#[test]
fn neoform_reads_the_mana_value_of_a_sacrificed_seven_drop() {
    let mut state = game();
    let neoform = in_hand(&mut state, ALICE, NEOFORM);
    let rider = permanent(&mut state, ALICE, "Allosaurus Rider");
    let griselbrand = in_library(&mut state, ALICE, &[GRISELBRAND])[0];
    green(&mut state, NEOFORM_GREEN);
    add_mana(&mut state, ALICE, ManaType::Blue, NEOFORM_BLUE);

    cast(&mut state, ALICE, neoform, vec![]).unwrap();
    choose_objects(&mut state, ALICE, &[rider]);
    resolve(&mut state);
    choose_named(&mut state, ALICE, GRISELBRAND);

    assert!(is_on_battlefield(&state, griselbrand));
    assert_eq!(
        state.effective_card(griselbrand).unwrap().power,
        Some(GRISELBRAND_MANA_VALUE)
    );
}

#[test]
fn planar_genesis_puts_a_chosen_land_onto_the_battlefield_tapped_and_bottoms_the_rest() {
    let mut state = game();
    let genesis = in_hand(&mut state, ALICE, GENESIS);
    let looked = in_library(&mut state, ALICE, &[BEARS, BOLT, FOREST, TITAN]);
    green(&mut state, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Blue, ONE_MANA);

    cast(&mut state, ALICE, genesis, vec![]).unwrap();
    resolve(&mut state);
    assert_eq!(offered(&state), [looked[2]]);
    choose_objects(&mut state, ALICE, &[looked[2]]);

    assert!(is_on_battlefield(&state, looked[2]));
    assert!(is_tapped(&state, looked[2]));
    let mut bottom = library_bottom(&state, ALICE, BOTTOM_AFTER_GENESIS);
    bottom.sort_unstable();
    assert_eq!(bottom, [looked[0], looked[1], looked[3]]);
    assert!(hand(&state, ALICE).is_empty());
}

#[test]
fn planar_genesis_without_a_land_puts_a_chosen_card_into_the_hand() {
    let mut state = game();
    let genesis = in_hand(&mut state, ALICE, GENESIS);
    let looked = in_library(&mut state, ALICE, &[BEARS, BOLT, FOREST, TITAN]);
    green(&mut state, ONE_MANA);
    add_mana(&mut state, ALICE, ManaType::Blue, ONE_MANA);

    cast(&mut state, ALICE, genesis, vec![]).unwrap();
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);
    assert_eq!(offered(&state).len(), GENESIS_LOOK);
    choose_objects(&mut state, ALICE, &[looked[3]]);

    assert_eq!(hand(&state, ALICE), [looked[3]]);
    assert!(!is_on_battlefield(&state, looked[2]));
}

#[test]
fn veil_of_summer_draws_only_after_an_opponent_cast_a_blue_or_black_spell() {
    for (bob_cast, cards_drawn) in [(false, 0), (true, 1)] {
        let mut state = game();
        let veil = in_hand(&mut state, ALICE, VEIL);
        in_library(&mut state, ALICE, &[FOREST]);
        if bob_cast {
            state
                .turn_trackers
                .record_spell_colors(BOB, &[Color::Black]);
        }
        green(&mut state, ONE_MANA);

        cast(&mut state, ALICE, veil, vec![]).unwrap();
        resolve(&mut state);

        assert_eq!(hand(&state, ALICE).len(), cards_drawn, "{bob_cast}");
    }
}

#[test]
fn veil_of_summer_gives_hexproof_from_black_and_stops_counterspells() {
    let mut state = game();
    let veil = in_hand(&mut state, ALICE, VEIL);
    let bears = permanent(&mut state, ALICE, BEARS);
    let elves = in_hand(&mut state, ALICE, ELVES);
    let push = in_hand(&mut state, BOB, PUSH);
    let counterspell = in_hand(&mut state, BOB, COUNTERSPELL);
    green(&mut state, 2);
    cast(&mut state, ALICE, veil, vec![]).unwrap();
    resolve(&mut state);

    bob_has_priority(&mut state);
    add_mana(&mut state, BOB, ManaType::Black, ONE_MANA);
    assert!(cast(&mut state, BOB, push, vec![object(bears)]).is_err());
    assert!(cast(&mut state, BOB, push, vec![player(ALICE)]).is_err());

    state.priority_index = 0;
    cast(&mut state, ALICE, elves, vec![]).unwrap();
    bob_has_priority(&mut state);
    add_mana(&mut state, BOB, ManaType::Blue, 2);
    cast(&mut state, BOB, counterspell, vec![object(elves)]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(is_on_battlefield(&state, elves));
}

#[test]
fn pact_of_negation_counters_a_spell_and_costs_the_game_unless_paid() {
    for pays in [false, true] {
        let mut state = game();
        let bolt = in_hand(&mut state, ALICE, BOLT);
        let pact = in_hand(&mut state, ALICE, PACT);
        add_mana(&mut state, ALICE, ManaType::Red, ONE_MANA);
        cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
        cast(&mut state, ALICE, pact, vec![object(bolt)]).unwrap();
        resolve(&mut state);

        assert_eq!(life(&state, BOB), STARTING_LIFE);
        assert!(graveyard(&state, ALICE).contains(&bolt));

        start_next_upkeep(&mut state);
        if pays {
            add_mana(&mut state, ALICE, ManaType::Blue, PACT_MANA);
        }
        resolve(&mut state);
        if state.pending_decision.is_some() {
            answer(&mut state, ALICE, DecisionAnswer::YesNo(pays));
        }
        check_state_and_triggers(&mut state);

        assert_eq!(state.get_player(ALICE).unwrap().has_lost, !pays, "{pays}");
    }
}

#[test]
fn casting_a_spell_records_its_colors_until_the_turn_ends() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_MANA);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();

    let trackers = &mut state.turn_trackers;
    assert!(trackers.cast_spell_of_color(ALICE, &[Color::Red]));
    assert!(!trackers.cast_spell_of_color(ALICE, &[Color::Blue, Color::Black]));
    assert!(!trackers.cast_spell_of_color(BOB, &[Color::Red]));
    trackers.reset_for_new_turn();
    assert!(!trackers.cast_spell_of_color(ALICE, &[Color::Red]));
}
