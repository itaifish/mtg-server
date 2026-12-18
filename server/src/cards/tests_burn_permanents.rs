use super::tests_affinity_support::paid;
use super::tests_burn_support::{BEARS, MOUNTAIN, STARTING_LIFE};
use super::tests_support::{
    add_mana, game, graveyard, in_graveyard, life, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::activate_ability;
use crate::game::mana::ManaType;
use crate::store::action::GameAction;

const SEAL: &str = "Seal of Fire";
const RING: &str = "Barbarian Ring";
const SEAL_ABILITY: usize = 0;
const RING_MANA_ABILITY: usize = 0;
const RING_THRESHOLD_ABILITY: usize = 1;
const SEAL_DAMAGE: i32 = 2;
const RING_DAMAGE: i32 = 2;
const RING_SELF_DAMAGE: i32 = 1;
const ONE_RED: u32 = 1;
const BELOW_THRESHOLD: usize = 6;

#[test]
fn seal_of_fire_is_sacrificed_to_deal_two_damage() {
    let mut state = game();
    let seal = permanent(&mut state, ALICE, SEAL);

    activate_ability(
        &mut state,
        ALICE,
        seal,
        SEAL_ABILITY,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&seal));
    assert_eq!(life(&state, BOB), STARTING_LIFE - SEAL_DAMAGE);
}

// CR 605.1a: the damage is part of the mana ability.
#[test]
fn barbarian_ring_adds_red_and_deals_one_damage_to_its_controller() {
    let mut state = game();
    let ring = permanent(&mut state, ALICE, RING);

    GameAction::ActivateManaAbility {
        object_id: ring,
        ability_index: RING_MANA_ABILITY,
        chosen_permanent: None,
        paying_for: None,
    }
    .apply(&mut state, ALICE)
    .unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Red), ONE_RED);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - RING_SELF_DAMAGE);
    assert_eq!(
        state.noncombat_damage_to_opponents_this_turn(BOB),
        RING_SELF_DAMAGE as u32
    );
}

// CR 207.2c: threshold needs seven or more cards in the graveyard.
#[test]
fn barbarian_ring_deals_two_damage_only_with_seven_cards_in_the_graveyard() {
    let mut state = game();
    let ring = permanent(&mut state, ALICE, RING);
    for _ in 0..BELOW_THRESHOLD {
        in_graveyard(&mut state, ALICE, BEARS);
    }
    add_mana(&mut state, ALICE, ManaType::Red, ONE_RED);
    let payment = [paid(ManaType::Red, ONE_RED)];

    let below = activate_ability(
        &mut state,
        ALICE,
        ring,
        RING_THRESHOLD_ABILITY,
        vec![player(BOB)],
        &payment,
    );
    assert!(below.is_err());

    in_graveyard(&mut state, ALICE, MOUNTAIN);
    activate_ability(
        &mut state,
        ALICE,
        ring,
        RING_THRESHOLD_ABILITY,
        vec![player(BOB)],
        &payment,
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&ring));
    assert_eq!(life(&state, BOB), STARTING_LIFE - RING_DAMAGE);
}
