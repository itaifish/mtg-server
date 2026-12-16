use super::tests_affinity_support::{choose, is_on_battlefield, paid};
use super::tests_control_support::choose_objects;
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_hand, in_library, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with, pass_priority};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::continuous::chosen_number_counter;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const STARTING_LIFE: i32 = 20;
const CHARGE: &str = "charge";
const EVOKE: CastWay = CastWay::Alternative(0);
const SCEPTER_COPY: usize = 0;
const CHANT_MANA_VALUE: u32 = 1;

/// Alice casts Isochron Scepter and exiles `card` with it.
fn scepter_with(state: &mut GameState, card: &str) -> ObjectId {
    let scepter = in_hand(state, ALICE, "Isochron Scepter");
    in_hand(state, ALICE, card);
    add_mana(state, ALICE, ManaType::Colorless, 2);
    cast(state, ALICE, scepter, vec![]).unwrap();
    resolve(state);
    resolve(state);
    answer(state, ALICE, DecisionAnswer::YesNo(true));
    choose(state, ALICE, card);
    scepter
}

fn activate_scepter(state: &mut GameState, scepter: ObjectId) {
    add_mana(state, ALICE, ManaType::Colorless, 2);
    let payment = [paid(ManaType::Colorless, 2)];
    activate_ability(state, ALICE, scepter, SCEPTER_COPY, vec![], &payment).unwrap();
    resolve(state);
}

// CR 707.12: the copy is cast, so Chalice of the Void triggers for it.
#[test]
fn chalice_of_the_void_counters_the_copy_isochron_scepter_casts() {
    let mut state = game();
    let scepter = scepter_with(&mut state, "Silence");
    let chalice = permanent(&mut state, BOB, "Chalice of the Void");
    state
        .objects
        .get_mut(&chalice)
        .unwrap()
        .add_counters(CounterType::Named(CHARGE.into()), CHANT_MANA_VALUE);
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    settle(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(state.exile.len(), 1, "only the imprinted card is in exile");
    pass_priority(&mut state, ALICE).unwrap();
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
}

// CR 101.2: a copy with the chosen mana value can't be cast, and it
// ceases to exist (CR 704.5e).
#[test]
fn sanctum_prelate_stops_the_copy_isochron_scepter_would_cast() {
    let mut state = game();
    let scepter = scepter_with(&mut state, "Silence");
    let prelate = permanent(&mut state, BOB, "Sanctum Prelate");
    state
        .objects
        .get_mut(&prelate)
        .unwrap()
        .add_counters(chosen_number_counter(CHANT_MANA_VALUE), 1);

    activate_scepter(&mut state, scepter);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(state.exile.len(), 1);
    assert_eq!(state.spells_cast_this_turn(ALICE), 1);
}

// Torpor Orb: neither the enters ability nor the evoke sacrifice triggers
// (CR 702.74a), so the evoked creature stays.
#[test]
fn an_evoked_solitude_stays_under_torpor_orb_and_exiles_nothing() {
    let mut state = game();
    permanent(&mut state, BOB, "Torpor Orb");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    let silence = in_hand(&mut state, ALICE, "Silence");
    let request = CastRequest {
        object_id: solitude,
        targets: Some(vec![]),
        way: Some(EVOKE),
        ..Default::default()
    };

    cast_spell_with(&mut state, ALICE, request).unwrap();
    choose_objects(&mut state, ALICE, &[silence]);
    settle(&mut state);

    assert!(is_on_battlefield(&state, solitude));
    assert!(is_on_battlefield(&state, guide));
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}

// CR 307.5: Teferi's controller counters at instant speed, and the
// opponent can't answer in kind.
#[test]
fn teferi_stops_an_opponents_counterspell_in_response() {
    let mut state = game();
    permanent(&mut state, ALICE, "Teferi, Time Raveler");
    let preordain = in_hand(&mut state, ALICE, "Preordain");
    let dispute = in_hand(&mut state, BOB, "Mystical Dispute");
    let top = in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"])[2];
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Blue, 1);

    cast(&mut state, ALICE, preordain, vec![]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    assert!(cast(&mut state, BOB, dispute, vec![object(preordain)]).is_err());
    pass_priority(&mut state, BOB).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
    assert_eq!(hand(&state, BOB), vec![dispute]);
}

// Rest in Peace exiles the cards a graveyard would get, so Day's Undoing
// shuffles only the hands, and the spell itself is exiled by ending the
// turn (CR 723.1b).
#[test]
fn days_undoing_under_rest_in_peace_shuffles_only_the_hands() {
    let mut state = game();
    permanent(&mut state, ALICE, "Rest in Peace");
    let undoing = in_hand(&mut state, ALICE, "Day's Undoing");
    let erode = in_hand(&mut state, ALICE, "Erode");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    in_library(&mut state, ALICE, &["Plains"; 8]);
    in_library(&mut state, BOB, &["Mountain"; 8]);
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    cast(&mut state, ALICE, erode, vec![object(guide)]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(false));
    assert!(state.exile.contains(&guide) && state.exile.contains(&erode));

    cast(&mut state, ALICE, undoing, vec![]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).is_empty());
    assert!(graveyard(&state, BOB).is_empty());
    assert!(state.exile.contains(&undoing));
    assert_eq!(state.active_player().id, BOB);
}
