//! CR 601.2f, 601.2h: the payment sent with a cast whose targets lower the
//! cost.

use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, pass_priority};
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const DISPUTE: &str = "Mystical Dispute";
const BLUE_SPELL: &str = "Preordain";
/// Trinisphere: a spell costs at least this much mana.
const FLOOR: u32 = 3;
const FULL_GENERIC: usize = 2;

/// Bob holds Mystical Dispute and has priority. Alice's blue spell is on
/// the stack.
struct Dispute {
    state: GameState,
    dispute: ObjectId,
    blue_spell: ObjectId,
}

fn card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    in_hand(state, owner, card_by_name(name).unwrap().clone())
}

fn dispute_at_a_blue_spell(with_cost_floor: bool) -> Dispute {
    let mut state = main_phase_game();
    if with_cost_floor {
        on_battlefield(
            &mut state,
            ALICE,
            card_by_name("Trinisphere").unwrap().clone(),
        );
    }
    let dispute = card(&mut state, BOB, DISPUTE);
    let blue_spell = card(&mut state, ALICE, BLUE_SPELL);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, FLOOR);
    let request = CastRequest {
        object_id: blue_spell,
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    Dispute {
        state,
        dispute,
        blue_spell,
    }
}

fn give_bob(game: &mut Dispute, mana: &[(ManaType, u32)]) {
    let pool = &mut game.state.get_player_mut(BOB).unwrap().mana_pool;
    for (mana_type, amount) in mana {
        pool.add(*mana_type, *amount);
    }
}

fn bob_has(game: &Dispute, mana_type: ManaType) -> u32 {
    game.state
        .get_player(BOB)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

/// One payment for the generic symbol and one blue mana for {U}.
fn payment(generic: &[ManaType]) -> Vec<SymbolPayment> {
    vec![
        SymbolPayment {
            paid_with: generic.to_vec(),
        },
        SymbolPayment {
            paid_with: vec![ManaType::Blue],
        },
    ]
}

fn bob_casts(game: &mut Dispute, payment: Vec<SymbolPayment>) -> bool {
    let request = CastRequest {
        object_id: game.dispute,
        payment: Some(payment),
        targets: Some(vec![SpellTarget::Object(game.blue_spell)]),
        ..Default::default()
    };
    cast_spell_with(&mut game.state, BOB, request).is_ok()
}

// The pool would pay the generic mana with green, which Bob has the most
// of. The payment names red.
#[test]
fn a_payment_that_fits_the_reduced_cost_is_the_mana_spent() {
    let mut game = dispute_at_a_blue_spell(true);
    give_bob(
        &mut game,
        &[
            (ManaType::Blue, 1),
            (ManaType::Red, 2),
            (ManaType::Green, 3),
        ],
    );

    let cast = bob_casts(&mut game, payment(&[ManaType::Red; FULL_GENERIC]));

    assert!(cast);
    assert_eq!(bob_has(&game, ManaType::Red), 0);
    assert_eq!(bob_has(&game, ManaType::Green), 3);
    assert_eq!(bob_has(&game, ManaType::Blue), 0);
}

#[test]
fn a_payment_with_no_mana_on_the_reduced_generic_symbol_is_kept() {
    let mut game = dispute_at_a_blue_spell(false);
    give_bob(&mut game, &[(ManaType::Blue, 1)]);

    let cast = bob_casts(&mut game, payment(&[]));

    assert!(cast);
    assert_eq!(bob_has(&game, ManaType::Blue), 0);
}

#[test]
fn a_payment_for_the_cost_before_the_reduction_is_replaced_by_the_pool() {
    let mut game = dispute_at_a_blue_spell(false);
    give_bob(&mut game, &[(ManaType::Blue, 3)]);

    let cast = bob_casts(&mut game, payment(&[ManaType::Blue; FULL_GENERIC]));

    assert!(cast);
    assert_eq!(bob_has(&game, ManaType::Blue), 2);
}

#[test]
fn a_payment_that_fits_the_reduced_cost_is_refused_when_the_pool_lacks_its_mana() {
    let mut game = dispute_at_a_blue_spell(true);
    give_bob(&mut game, &[(ManaType::Blue, 1), (ManaType::Green, 2)]);

    let cast = bob_casts(&mut game, payment(&[ManaType::Red; FULL_GENERIC]));

    assert!(!cast);
    assert_eq!(bob_has(&game, ManaType::Green), 2);
    assert_eq!(bob_has(&game, ManaType::Blue), 1);
}
