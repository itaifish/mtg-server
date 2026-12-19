//! CR 113.6d: an alternative cost that names no zone can be paid for a
//! card cast from exile, such as a card that Ragavan, Nimble Pilferer
//! exiled.

use super::tests_support::{
    add_mana, attack_bob, game, hand, in_hand, in_library, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::combat::declare_blockers;
use crate::engine::actions::legality::castable_ways;
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::Phase;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const SKEWER: &str = "Skewer the Critics";
const SOLITUDE: &str = "Solitude";
const WHITE_CARD: &str = "Ephemerate";
const RAGAVAN: &str = "Ragavan, Nimble Pilferer";
const LAND: &str = "Plains";
const ONE_RED: u32 = 1;
const LIFE_LOST: u32 = 1;
const ALTERNATIVE: CastWay = CastWay::Alternative(0);

/// Alice's Ragavan deals combat damage to Bob and exiles `name` from the
/// top of his library, so Alice may cast it this turn.
fn game_after_ragavan_exiles(name: &str) -> (GameState, ObjectId) {
    let mut state = game();
    let card = in_library(&mut state, BOB, &[LAND, name])[1];
    let ragavan = permanent(&mut state, ALICE, RAGAVAN);
    attack_bob(&mut state, &[ragavan]);
    resolve(&mut state);
    declare_blockers(&mut state, BOB, vec![]).unwrap();
    while state.phase != Phase::PostcombatMain {
        resolve(&mut state);
    }
    assert!(state.exile.contains(&card));
    assert!(state.may_cast_from_exile(ALICE, card));
    (state, card)
}

#[test]
fn ragavan_lets_alice_cast_the_exiled_skewer_for_its_spectacle_cost() {
    let (mut state, skewer) = game_after_ragavan_exiles(SKEWER);
    assert_eq!(state.opponents_who_lost_life_this_turn(ALICE), 1);
    add_mana(&mut state, ALICE, ManaType::Red, ONE_RED);

    assert!(castable_ways(&state, ALICE, skewer)
        .unwrap()
        .contains(&ALTERNATIVE));
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: skewer,
            targets: Some(vec![player(BOB)]),
            way: Some(ALTERNATIVE),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.stack.contains(&skewer));
    assert_eq!(state.cast_record(skewer).unwrap().way, ALTERNATIVE);
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), 0);
}

#[test]
fn ragavan_lets_alice_evoke_the_exiled_solitude_by_exiling_a_white_card() {
    let (mut state, solitude) = game_after_ragavan_exiles(SOLITUDE);
    let white_card = in_hand(&mut state, ALICE, WHITE_CARD);

    assert!(castable_ways(&state, ALICE, solitude)
        .unwrap()
        .contains(&ALTERNATIVE));
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: solitude,
            way: Some(ALTERNATIVE),
            cost_objects: Some(vec![white_card]),
            ..Default::default()
        },
    )
    .unwrap();

    assert!(state.stack.contains(&solitude));
    assert!(state.exile.contains(&white_card));
    assert!(!hand(&state, ALICE).contains(&white_card));
}

// CR 118.9a: a card cast without paying its mana cost has no other
// alternative cost to pay.
#[test]
fn a_card_alice_may_cast_free_from_exile_has_no_spectacle_way() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.move_object(skewer, ZoneType::Exile);
    let object = state.object_epoch(skewer).unwrap();
    state.add_rule_effect(
        RuleEffectKind::MayCastFree {
            object,
            player: ALICE.into(),
            mana_value_below: None,
        },
        Duration::UntilEndOfTurn,
    );
    state.lose_life(BOB, LIFE_LOST);

    assert_eq!(
        castable_ways(&state, ALICE, skewer).unwrap(),
        vec![CastWay::Normal]
    );
}

#[test]
fn a_card_in_the_graveyard_with_no_permission_has_no_spectacle_way() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.move_object(skewer, ZoneType::Graveyard);
    state.lose_life(BOB, LIFE_LOST);

    assert!(castable_ways(&state, ALICE, skewer).is_err());
}
