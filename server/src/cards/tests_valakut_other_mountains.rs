use super::tests_affinity_support::cast_way;
use super::tests_allosaurus_support::{choose_objects, BEARS};
use super::tests_amulet_lands::choose_named;
use super::tests_support::{
    add_mana, answer, cast, game, in_hand, in_library, life, object, permanent, player, resolve,
    ALICE, BOB,
};
use super::tests_valakut_support::{
    resolve_saying_yes, target_if_asked, FOREST, MOUNTAIN, STARTING_LIFE, VALAKUT, VALAKUT_DAMAGE,
};
use crate::engine::actions::play_land;
use crate::game::card::ObjectId;
use crate::game::casting::CastWay;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};

const COLLAPSE: &str = "Mine Collapse";
const SCAPESHIFT: &str = "Scapeshift";
const SACRIFICE_A_MOUNTAIN: CastWay = CastWay::Alternative(0);
const SCAPESHIFT_GREEN: u32 = 4;
const LANDS_SHIFTED: usize = 3;

struct Board {
    state: GameState,
    mountains: Vec<ObjectId>,
    creature: ObjectId,
}

fn valakut_with_mountains(mountains: usize) -> Board {
    let mut state = game();
    permanent(&mut state, ALICE, VALAKUT);
    let mountains = (0..mountains)
        .map(|_| permanent(&mut state, ALICE, MOUNTAIN))
        .collect();
    let creature = permanent(&mut state, BOB, BEARS);
    Board {
        state,
        mountains,
        creature,
    }
}

/// Alice plays a Mountain, aims the Valakut trigger at Bob, then
/// sacrifices `sacrificed` to Mine Collapse while the trigger waits.
fn play_mountain_then_sacrifice(board: &mut Board, sacrificed: Option<ObjectId>) {
    let state = &mut board.state;
    let entering = in_hand(state, ALICE, MOUNTAIN);
    play_land(state, ALICE, entering).unwrap();
    target_if_asked(state, player(BOB));
    assert_eq!(state.stack.len(), 1);

    let sacrificed = sacrificed.unwrap_or(entering);
    let collapse = in_hand(state, ALICE, COLLAPSE);
    cast_way(
        state,
        ALICE,
        collapse,
        SACRIFICE_A_MOUNTAIN,
        vec![object(board.creature)],
    );
    if state.pending_decision.is_some() {
        choose_objects(state, ALICE, &[sacrificed]);
    }
    resolve(state);
    assert!(!state.battlefield.contains(&sacrificed));
}

// CR 603.4: five other Mountains are still there as the trigger resolves,
// so the Mountain that entered is not needed.
#[test]
fn valakut_deals_damage_when_the_entered_mountain_is_sacrificed_in_response() {
    let mut board = valakut_with_mountains(5);

    play_mountain_then_sacrifice(&mut board, None);
    resolve_saying_yes(&mut board.state);

    assert_eq!(life(&board.state, BOB), STARTING_LIFE - VALAKUT_DAMAGE);
}

#[test]
fn valakut_deals_no_damage_when_four_other_mountains_remain() {
    let mut board = valakut_with_mountains(5);
    let first = board.mountains[0];

    play_mountain_then_sacrifice(&mut board, Some(first));
    resolve(&mut board.state);

    assert!(board.state.pending_decision.is_none());
    assert!(board.state.stack.is_empty());
    assert_eq!(life(&board.state, BOB), STARTING_LIFE);
}

/// Alice casts Scapeshift, sacrifices three Forests and finds three
/// Mountains, which enter at the same time.
fn scapeshift_into_three_mountains(mountains_before: usize) -> GameState {
    let mut state = game();
    for _ in 0..LANDS_SHIFTED {
        permanent(&mut state, ALICE, FOREST);
    }
    permanent(&mut state, ALICE, VALAKUT);
    for _ in 0..mountains_before {
        permanent(&mut state, ALICE, MOUNTAIN);
    }
    in_library(&mut state, ALICE, &[MOUNTAIN; LANDS_SHIFTED]);
    let scapeshift = in_hand(&mut state, ALICE, SCAPESHIFT);
    add_mana(&mut state, ALICE, ManaType::Green, SCAPESHIFT_GREEN);
    cast(&mut state, ALICE, scapeshift, vec![]).unwrap();
    resolve(&mut state);
    let forests = (0..LANDS_SHIFTED as u32).collect();
    answer(&mut state, ALICE, DecisionAnswer::Modes(forests));
    for _ in 0..LANDS_SHIFTED {
        choose_named(&mut state, ALICE, MOUNTAIN);
    }
    state
}

/// Aims every Valakut trigger at Bob and resolves the stack, saying yes.
fn resolve_triggers_at_bob(state: &mut GameState) -> usize {
    let mut triggers = 0;
    while state.pending_decision.is_some() {
        target_if_asked(state, player(BOB));
    }
    while !state.stack.is_empty() {
        resolve_saying_yes(state);
        triggers += 1;
    }
    triggers
}

// CR 603.2, 603.4: each Mountain that enters at the same time sees the
// others as "other Mountains".
#[test]
fn scapeshift_for_three_mountains_beside_three_triggers_valakut_three_times() {
    let mut state = scapeshift_into_three_mountains(3);

    let triggers = resolve_triggers_at_bob(&mut state);

    assert_eq!(triggers, LANDS_SHIFTED);
    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - VALAKUT_DAMAGE * LANDS_SHIFTED as i32
    );
}

#[test]
fn scapeshift_for_three_mountains_beside_two_does_not_trigger_valakut() {
    let state = scapeshift_into_three_mountains(2);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(life(&state, BOB), STARTING_LIFE);
}
