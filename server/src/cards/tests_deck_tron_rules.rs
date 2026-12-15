use super::tests_support::{
    add_mana, answer, cast, game, in_hand, object, permanent, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::{activate_ability, activate_mana_ability};
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const KARN_PLUS_ONE: usize = 0;
const KARN_MINUS_TWO: usize = 1;
const STATION: usize = 0;
const MIND_STONE_MANA: usize = 0;
const ONLY_CANDIDATE: u32 = 0;
const ZERO_X: u32 = 0;
const CHARGE: &str = "charge";
const KARN_AFTER_PLUS_ONE: u32 = 6;
const BEARS_POWER: u32 = 2;

fn in_zone(state: &GameState, object_id: u64) -> Option<ZoneType> {
    state.find_zone(object_id).map(|(zone, _)| zone)
}

fn attack(state: &mut GameState, attacker: u64) -> bool {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let mut trial = state.clone();
    declare_attackers(
        &mut trial,
        ALICE,
        vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
    )
    .is_ok()
}

/// CR 107.3, 704.5f: Walking Ballista cast for X = 0 enters with no counters
/// and dies as a 0/0.
#[test]
fn walking_ballista_cast_for_zero_dies() {
    let mut state = game();
    let ballista = in_hand(&mut state, ALICE, "Walking Ballista");

    cast(&mut state, ALICE, ballista, vec![]).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Number(ZERO_X));
    resolve(&mut state);

    assert_eq!(in_zone(&state, ballista), Some(ZoneType::Graveyard));
}

/// CR 613.4b, 704.5f: Karn's +1 makes an artifact with mana value 0 a 0/0
/// creature, and it dies.
#[test]
fn karn_animating_a_zero_mana_value_artifact_kills_it() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let crypt = permanent(&mut state, BOB, "Tormod's Crypt");

    activate_ability(
        &mut state,
        ALICE,
        karn,
        KARN_PLUS_ONE,
        vec![object(crypt)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(in_zone(&state, crypt), Some(ZoneType::Graveyard));
}

/// "Up to one target": Karn's +1 can be activated with no target.
#[test]
fn karn_plus_one_needs_no_target() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");

    activate_ability(&mut state, ALICE, karn, KARN_PLUS_ONE, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(state.objects[&karn].total_loyalty(), KARN_AFTER_PLUS_ONE);
}

/// Karn's static stops only the artifacts of his controller's opponents.
#[test]
fn karn_does_not_stop_his_controllers_artifacts() {
    let mut state = game();
    permanent(&mut state, ALICE, "Karn, the Great Creator");
    let stone = permanent(&mut state, ALICE, "Mind Stone");

    activate_mana_ability(&mut state, ALICE, stone, MIND_STONE_MANA).unwrap();
}

/// Karn's -2 is a "may": the controller can take nothing.
#[test]
fn karn_minus_two_can_take_nothing() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let exiled = permanent(&mut state, ALICE, "Mind Stone");
    state.move_object(exiled, ZoneType::Exile);
    let hand_before = state.player_zones[ALICE].hand.len();

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));

    assert_eq!(state.player_zones[ALICE].hand.len(), hand_before);
    assert_eq!(in_zone(&state, exiled), Some(ZoneType::Exile));
}

/// Karn's -2 can take a face-up artifact card its controller owns from exile.
#[test]
fn karn_minus_two_takes_an_artifact_from_exile() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let exiled = permanent(&mut state, ALICE, "Mind Stone");
    state.move_object(exiled, ZoneType::Exile);

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(exiled)]),
    );

    assert_eq!(in_zone(&state, exiled), Some(ZoneType::Hand));
}

/// Ensnaring Bridge counts the cards in its controller's hand and the
/// attacker's power after counters.
#[test]
fn ensnaring_bridge_uses_its_controllers_hand_and_current_power() {
    let mut state = game();
    permanent(&mut state, BOB, "Ensnaring Bridge");
    state.player_zones.get_mut(BOB).unwrap().hand.clear();
    in_hand(&mut state, BOB, "Wastes");
    let elf = permanent(&mut state, ALICE, "Elvish Mystic");

    assert!(
        attack(&mut state, elf),
        "a 1/1 attacks while Bob holds one card"
    );

    state
        .objects
        .get_mut(&elf)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);
    assert!(!attack(&mut state, elf), "a 2/2 cannot attack");
}

/// CR 702.184a: station taps another creature as a cost without the tap
/// symbol, so a creature that just arrived can be tapped for it.
#[test]
fn station_can_tap_a_creature_with_summoning_sickness() {
    let mut state = game();
    let ship = permanent(&mut state, ALICE, "Extinguisher Battleship");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    state.objects.get_mut(&bears).unwrap().summoning_sick = true;

    activate_ability(&mut state, ALICE, ship, STATION, vec![], &[]).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![ONLY_CANDIDATE]),
    );
    resolve(&mut state);

    assert!(state.objects[&bears].tapped);
    assert_eq!(
        state.objects[&ship].counter_count(&CounterType::Named(CHARGE.into())),
        BEARS_POWER
    );
}

/// "Up to one target": casting Ugin with no colored permanent around still
/// puts the cast trigger on the stack without a target.
#[test]
fn ugin_can_be_cast_with_no_colored_permanent() {
    let mut state = game();
    let ugin = in_hand(&mut state, ALICE, "Ugin, Eye of the Storms");
    add_mana(&mut state, ALICE, ManaType::Colorless, 7);

    cast(&mut state, ALICE, ugin, vec![]).unwrap();
    while !state.stack.is_empty() || state.pending_decision.is_some() {
        if state.pending_decision.is_some() {
            answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
        } else {
            resolve(&mut state);
        }
    }

    assert_eq!(in_zone(&state, ugin), Some(ZoneType::Battlefield));
}
