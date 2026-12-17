use super::tests_affinity_support::{choose, is_on_battlefield, plus_one_counters};
use super::tests_control_support::{choose_objects, legal_objects};
use super::tests_rakdos_support::{answer_first, settle};
use super::tests_support::{
    add_mana, answer, attack_bob, game, graveyard, hand, in_hand, in_library, life, object,
    permanent, player, power_toughness, resolve, ALICE, BOB,
};
use super::tests_toolbox_support::{block, minus_one_counters};
use crate::engine::actions::{activate_ability, check_state_and_triggers};
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::DecisionAnswer;

const YAWGMOTH: &str = "Yawgmoth, Thran Physician";
const WOLF: &str = "Young Wolf";
const LIONS: &str = "Savannah Lions";
const GIANT: &str = "Hill Giant";
const BOROMIR: &str = "Boromir, Warden of the Tower";
const GRIST: &str = "Grist, the Hunger Tide";
const WEAKEN: usize = 0;
const PROLIFERATE: usize = 1;
const STARTING_LIFE: i32 = 20;
const GRIST_LOYALTY: u32 = 3;

// CR 702.93a
#[test]
fn young_wolf_returns_with_a_counter_when_it_dies_without_one() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);

    state.sacrifice(ALICE, wolf);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert!(is_on_battlefield(&state, wolf));
    assert_eq!(plus_one_counters(&state, wolf), 1);
    assert_eq!(power_toughness(&state, wolf), (2, 2));
}

// CR 702.93a: "if it had no +1/+1 counters on it".
#[test]
fn young_wolf_stays_dead_when_it_dies_with_a_counter() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);
    state.put_counters(wolf, CounterType::plus_one_plus_one(), 1);

    state.sacrifice(ALICE, wolf);
    check_state_and_triggers(&mut state);
    settle(&mut state);

    assert_eq!(graveyard(&state, ALICE), vec![wolf]);
}

// CR 400.7: the card that left the graveyard is a new object.
#[test]
fn young_wolf_does_not_return_once_it_has_left_the_graveyard() {
    let mut state = game();
    let wolf = permanent(&mut state, ALICE, WOLF);

    state.sacrifice(ALICE, wolf);
    check_state_and_triggers(&mut state);
    state.move_object(wolf, crate::game::zone::ZoneType::Exile);
    settle(&mut state);

    assert!(state.exile.contains(&wolf));
}

// CR 702.16f
#[test]
fn yawgmoth_cant_be_blocked_by_a_human() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let human = permanent(&mut state, BOB, BOROMIR);
    let wolf = permanent(&mut state, BOB, WOLF);
    attack_bob(&mut state, &[yawgmoth]);

    assert!(block(&mut state, BOB, human, yawgmoth).is_err());
    block(&mut state, BOB, wolf, yawgmoth).unwrap();
}

#[test]
fn yawgmoth_pays_life_and_a_creature_to_shrink_a_creature_and_draw() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let wolf = permanent(&mut state, ALICE, WOLF);
    let lions = permanent(&mut state, BOB, LIONS);
    let top = in_library(&mut state, ALICE, &["Forest"])[0];

    activate_ability(
        &mut state,
        ALICE,
        yawgmoth,
        WEAKEN,
        vec![object(lions)],
        &[],
    )
    .unwrap();
    choose(&mut state, ALICE, WOLF);
    settle(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE - 1);
    assert_eq!(graveyard(&state, BOB), vec![lions]);
    assert_eq!(hand(&state, ALICE), vec![top]);
    // CR 702.93a: the sacrificed Young Wolf came back.
    assert_eq!(plus_one_counters(&state, wolf), 1);
}

// CR 601.2c: "up to one target".
#[test]
fn yawgmoth_draws_with_no_target() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    permanent(&mut state, ALICE, LIONS);
    let top = in_library(&mut state, ALICE, &["Forest"])[0];

    activate_ability(&mut state, ALICE, yawgmoth, WEAKEN, vec![], &[]).unwrap();
    choose(&mut state, ALICE, LIONS);
    settle(&mut state);

    assert_eq!(hand(&state, ALICE), vec![top]);
    assert_eq!(minus_one_counters(&state, yawgmoth), 0);
}

#[test]
fn yawgmoth_cant_sacrifice_himself() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    permanent(&mut state, BOB, LIONS);

    assert!(activate_ability(&mut state, ALICE, yawgmoth, WEAKEN, vec![], &[]).is_err());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

// CR 704.5q: the -1/-1 counter and the +1/+1 counter remove each other,
// so the creature with undying can return again.
#[test]
fn yawgmoth_takes_the_undying_counter_off_a_returned_creature() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let first = permanent(&mut state, ALICE, WOLF);
    let second = permanent(&mut state, ALICE, WOLF);
    state.put_counters(second, CounterType::plus_one_plus_one(), 1);
    in_library(&mut state, ALICE, &["Forest"]);

    activate_ability(
        &mut state,
        ALICE,
        yawgmoth,
        WEAKEN,
        vec![object(second)],
        &[],
    )
    .unwrap();
    let wolves = legal_wolves(&state);
    assert_eq!(wolves, 2);
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    settle(&mut state);

    assert!(is_on_battlefield(&state, first));
    assert_eq!(plus_one_counters(&state, first), 1);
    assert_eq!(plus_one_counters(&state, second), 0);
    assert_eq!(minus_one_counters(&state, second), 0);
}

fn legal_wolves(state: &crate::game::state::GameState) -> usize {
    match &state.pending_decision.as_ref().expect("a decision").kind {
        crate::game::state::DecisionKind::ChooseMode { options, .. } => {
            options.iter().filter(|option| *option == WOLF).count()
        }
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

// CR 701.34a
#[test]
fn yawgmoth_proliferates_the_chosen_permanents_only() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let grown = permanent(&mut state, ALICE, WOLF);
    let shrunk = permanent(&mut state, BOB, YAWGMOTH);
    let bare = permanent(&mut state, BOB, WOLF);
    state.put_counters(grown, CounterType::plus_one_plus_one(), 1);
    state.put_counters(shrunk, CounterType::minus_one_minus_one(), 1);
    in_hand(&mut state, ALICE, "Forest");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    activate_ability(&mut state, ALICE, yawgmoth, PROLIFERATE, vec![], &[]).unwrap();
    answer_first(&mut state);
    assert!(hand(&state, ALICE).is_empty());
    resolve(&mut state);

    let legal = legal_objects(&state);
    assert!(legal.contains(&grown) && legal.contains(&shrunk));
    assert!(!legal.contains(&bare) && !legal.contains(&yawgmoth));
    choose_objects(&mut state, ALICE, &[grown]);

    assert_eq!(plus_one_counters(&state, grown), 2);
    assert_eq!(minus_one_counters(&state, shrunk), 1);
}

// CR 701.34a: "any number", so none is a legal choice.
#[test]
fn yawgmoth_can_proliferate_nothing() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let shrunk = permanent(&mut state, ALICE, GIANT);
    state.put_counters(shrunk, CounterType::minus_one_minus_one(), 1);
    in_hand(&mut state, ALICE, "Forest");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    activate_ability(&mut state, ALICE, yawgmoth, PROLIFERATE, vec![], &[]).unwrap();
    answer_first(&mut state);
    resolve(&mut state);
    choose_objects(&mut state, ALICE, &[]);

    assert_eq!(minus_one_counters(&state, shrunk), 1);
}

// CR 701.34a: loyalty counters and counters on players are counters too.
#[test]
fn yawgmoth_proliferates_loyalty_and_poison_counters() {
    let mut state = game();
    let yawgmoth = permanent(&mut state, ALICE, YAWGMOTH);
    let grist = permanent(&mut state, ALICE, GRIST);
    state.get_player_mut(BOB).unwrap().poison_counters = 1;
    in_hand(&mut state, ALICE, "Forest");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    activate_ability(&mut state, ALICE, yawgmoth, PROLIFERATE, vec![], &[]).unwrap();
    answer_first(&mut state);
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB), object(grist)]),
    );

    assert_eq!(state.objects[&grist].total_loyalty(), GRIST_LOYALTY + 1);
    assert_eq!(state.get_player(BOB).unwrap().poison_counters, 2);
    assert_eq!(state.get_player(ALICE).unwrap().poison_counters, 0);
}
