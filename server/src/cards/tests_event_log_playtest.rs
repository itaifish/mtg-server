use super::tests_affinity_support::cast_way;
use super::tests_allosaurus_support::choose_objects;
use super::tests_support::{
    add_mana, answer, cast, game, in_hand, in_library, object, permanent, player, resolve, ALICE,
    BOB,
};
use crate::game::ability::chosen_color_counter;
use crate::game::casting::CastWay;
use crate::game::counter::CounterType;
use crate::game::event::GameEvent;
use crate::game::mana::{Color, ManaType};
use crate::game::state::{AttackTarget, DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const BOLT: &str = "Lightning Bolt";
const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const PHELIA: &str = "Phelia, Exuberant Shepherd";
const GUIDE: &str = "Guide of Souls";
const RIDER: &str = "Allosaurus Rider";
const TITAN: &str = "Primeval Titan";
const ELVES: &str = "Llanowar Elves";
const WILDFIRE: &str = "Cleansing Wildfire";
const TOWER: &str = "Urza's Tower";
const RIDDLER: &str = "Quantum Riddler";
const PITCH: CastWay = CastWay::Alternative(0);
const ENERGY_GAINED: u32 = 3;
const ENERGY_PAID: u32 = 2;
const ONE: u32 = 1;
const TWO: u32 = 2;

fn log(state: &GameState) -> Vec<String> {
    state
        .event_log
        .entries()
        .map(|entry| entry.display_text())
        .collect()
}

fn assert_logged(state: &GameState, line: &str) {
    let log = log(state);
    assert!(
        log.iter().any(|entry| entry == line),
        "{line:?} not in {log:?}"
    );
}

#[test]
fn an_instant_that_resolves_is_logged() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, BOLT);
    add_mana(&mut state, ALICE, ManaType::Red, ONE);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();

    resolve(&mut state);

    assert_logged(&state, "Lightning Bolt resolved");
}

#[test]
fn a_spell_whose_target_is_gone_does_not_resolve() {
    let mut state = game();
    let bolt = in_hand(&mut state, ALICE, BOLT);
    let guide = permanent(&mut state, BOB, GUIDE);
    add_mana(&mut state, ALICE, ManaType::Red, ONE);
    cast(&mut state, ALICE, bolt, vec![object(guide)]).unwrap();
    state.move_object(guide, ZoneType::Graveyard);

    resolve(&mut state);

    assert_logged(
        &state,
        "Lightning Bolt did not resolve because all its targets are illegal",
    );
}

#[test]
fn a_creature_spell_resolves_and_enters() {
    let mut state = game();
    let guide = in_hand(&mut state, ALICE, GUIDE);
    add_mana(&mut state, ALICE, ManaType::White, ONE);
    cast(&mut state, ALICE, guide, vec![]).unwrap();

    resolve(&mut state);

    assert_logged(&state, &format!("{GUIDE} resolved"));
    assert_logged(&state, &format!("{GUIDE} entered the battlefield"));
}

#[test]
fn names_with_commas_are_set_apart_with_semicolons() {
    let mut state = game();
    let attackers = [PHELIA, RAGAVAN, GUIDE].map(|name| {
        (
            permanent(&mut state, ALICE, name),
            AttackTarget::Player(BOB.into()),
        )
    });

    state.emit_event(&GameEvent::Attacking {
        player_id: ALICE.into(),
        attackers: attackers.to_vec(),
    });

    assert_logged(
        &state,
        &format!("Alice attacked with {PHELIA}; {RAGAVAN} and {GUIDE}"),
    );
}

#[test]
fn energy_gained_and_paid_is_logged() {
    let mut state = game();

    state.gain_energy(ALICE, ENERGY_GAINED);
    assert!(state.pay_energy(ALICE, ENERGY_PAID));

    assert_logged(&state, "Alice got 3 energy");
    assert_logged(&state, "Alice paid 2 energy");
}

#[test]
fn a_counter_put_on_a_permanent_is_logged_and_a_record_is_not() {
    let mut state = game();
    let phelia = permanent(&mut state, ALICE, PHELIA);
    let before = log(&state).len();

    state.put_counters(phelia, CounterType::plus_one_plus_one(), ONE);
    state.put_counters(phelia, chosen_color_counter(Color::Red), ONE);
    state.put_counters(phelia, CounterType::Named("oil".into()), TWO);

    assert_eq!(
        log(&state)[before..],
        [
            format!("{PHELIA} got a +1/+1 counter"),
            format!("{PHELIA} got 2 oil counters"),
        ]
    );
}

#[test]
fn the_cards_exiled_to_cast_allosaurus_rider_are_logged() {
    let mut state = game();
    let rider = in_hand(&mut state, ALICE, RIDER);
    let titan = in_hand(&mut state, ALICE, TITAN);
    let elves = in_hand(&mut state, ALICE, ELVES);

    cast_way(&mut state, ALICE, rider, PITCH, vec![]);
    choose_objects(&mut state, ALICE, &[titan, elves]);

    assert_logged(&state, &format!("Alice exiled {TITAN} from their hand"));
    assert_logged(&state, &format!("Alice exiled {ELVES} from their hand"));
    assert_logged(
        &state,
        &format!("Alice cast {RIDER} for its alternative cost"),
    );
}

#[test]
fn a_card_exiled_from_a_library_and_returned_from_exile_is_logged() {
    let mut state = game();
    let [bolt] = in_library(&mut state, BOB, &[BOLT]).try_into().unwrap();
    let guide = permanent(&mut state, BOB, GUIDE);

    state.move_object(bolt, ZoneType::Exile);
    state.move_object(guide, ZoneType::Exile);
    state.move_object(guide, ZoneType::Battlefield);

    assert_logged(&state, &format!("{BOLT} was exiled from Bob's library"));
    assert_logged(
        &state,
        &format!("{GUIDE} returned to the battlefield from exile"),
    );
}

#[test]
fn a_warped_permanent_says_why_it_was_exiled() {
    let mut state = game();
    let riddler = permanent(&mut state, ALICE, RIDDLER);

    state.exile_warped(riddler);

    assert_logged(
        &state,
        &format!("Alice may cast {RIDDLER} from exile on a later turn (warp)"),
    );
}

#[test]
fn a_search_that_finds_nothing_is_logged() {
    let mut state = game();
    let wildfire = in_hand(&mut state, ALICE, WILDFIRE);
    let tower = permanent(&mut state, BOB, TOWER);
    add_mana(&mut state, ALICE, ManaType::Red, TWO);
    cast(&mut state, ALICE, wildfire, vec![object(tower)]).unwrap();

    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(true));

    assert_logged(&state, "Bob searched their library and found nothing");
}
