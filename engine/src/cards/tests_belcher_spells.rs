use super::tests_affinity_support::{cast_way, resolve_all};
use super::tests_allosaurus_support::{choose_objects, offered, offered_names};
use super::tests_belcher_support::{BEARS, BELCHER, BLOOM, BOLT, ISLAND, SPECIMEN, TRAINER};
use super::tests_living_end_support::choose_named;
use super::tests_ponza_support::{bob_has_priority, is_tapped, library, zone_of};
use super::tests_support::{
    add_mana, answer, game, graveyard, hand, in_hand, in_library, object, permanent, player,
    resolve, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, play_land};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const SHOAL: &str = "Disrupting Shoal";
const JWARI: &str = "Jwari Disruption";
const FLARE: &str = "Flare of Denial";
const WHIR: &str = "Whir of Invention";
const TEACHINGS: &str = "Waterlogged Teachings";
const RAY: &str = "Suppression Ray";
const SEA_GATE: &str = "Sea Gate Restoration";
const FLUSTERSTORM: &str = "Flusterstorm";
const PREORDAIN: &str = "Preordain";
const NOTHING: &str = "Find nothing";
const ALTERNATIVE: CastWay = CastWay::Alternative(0);
const SHOAL_X: u32 = 1;
const SHOAL_BLUE: u32 = 2;
const WHIR_X: u32 = 4;
const WHIR_BLUE: u32 = 3;
const TEACHINGS_MANA: u32 = 4;
const RAY_MANA: u32 = 5;
const SEA_GATE_MANA: u32 = 7;
const HAND_BEFORE_SEA_GATE: usize = 2;
const ENERGY: u32 = 1;
const BEARS_MANA: u32 = 2;

fn alice_casts_bears(state: &mut GameState) -> ObjectId {
    let bears = in_hand(state, ALICE, BEARS);
    add_mana(state, ALICE, ManaType::Green, BEARS_MANA);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: bears,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    bob_has_priority(state);
    bears
}

fn alice_casts_bolt(state: &mut GameState) -> ObjectId {
    let bolt = in_hand(state, ALICE, BOLT);
    add_mana(state, ALICE, ManaType::Red, 1);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: bolt,
            targets: Some(vec![player(BOB)]),
            ..Default::default()
        },
    )
    .unwrap();
    bob_has_priority(state);
    bolt
}

fn bob_casts(state: &mut GameState, card: ObjectId, way: CastWay, x: Option<u32>, spell: ObjectId) {
    cast_spell_with(
        state,
        BOB,
        CastRequest {
            object_id: card,
            targets: Some(vec![object(spell)]),
            way: Some(way),
            x,
            ..Default::default()
        },
    )
    .unwrap();
}

// CR 118.9: X is the mana value of the exiled blue card.
#[test]
fn disrupting_shoal_pitching_a_two_drop_counters_a_two_mana_spell() {
    let mut state = game();
    let bears = alice_casts_bears(&mut state);
    let shoal = in_hand(&mut state, BOB, SHOAL);
    let trainer = in_hand(&mut state, BOB, TRAINER);

    bob_casts(&mut state, shoal, ALTERNATIVE, None, bears);
    choose_objects(&mut state, BOB, &[trainer]);
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bears));
    assert_eq!(zone_of(&state, trainer), Some(ZoneType::Exile));
}

#[test]
fn disrupting_shoal_does_not_counter_a_spell_of_another_mana_value() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let shoal = in_hand(&mut state, BOB, SHOAL);
    let trainer = in_hand(&mut state, BOB, TRAINER);

    bob_casts(&mut state, shoal, ALTERNATIVE, None, bolt);
    choose_objects(&mut state, BOB, &[trainer]);
    resolve(&mut state);

    assert!(state.stack.contains(&bolt));
}

#[test]
fn disrupting_shoal_cast_for_x_counters_a_spell_with_that_mana_value() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let shoal = in_hand(&mut state, BOB, SHOAL);
    add_mana(&mut state, BOB, ManaType::Blue, SHOAL_X + SHOAL_BLUE);

    bob_casts(&mut state, shoal, CastWay::Normal, Some(SHOAL_X), bolt);
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn disrupting_shoal_offers_only_the_blue_cards_in_the_hand() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let shoal = in_hand(&mut state, BOB, SHOAL);
    let trainer = in_hand(&mut state, BOB, TRAINER);
    in_hand(&mut state, BOB, BEARS);

    bob_casts(&mut state, shoal, ALTERNATIVE, None, bolt);

    assert_eq!(offered(&state), vec![trainer]);
}

#[test]
fn jwari_disruption_counters_a_spell_whose_controller_cannot_pay_one() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let jwari = in_hand(&mut state, BOB, JWARI);
    add_mana(&mut state, BOB, ManaType::Blue, 2);

    bob_casts(&mut state, jwari, CastWay::Normal, None, bolt);
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn jwari_ruins_enters_tapped() {
    let mut state = game();
    let jwari = in_hand(&mut state, ALICE, JWARI);

    play_land(&mut state, ALICE, jwari).unwrap();

    assert!(state.battlefield.contains(&jwari));
    assert!(is_tapped(&state, jwari));
}

// CR 118.9: the alternative cost is a nontoken blue creature.
#[test]
fn flare_of_denial_sacrifices_a_blue_creature_to_counter_a_spell() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let flare = in_hand(&mut state, BOB, FLARE);
    let trainer = permanent(&mut state, BOB, TRAINER);
    permanent(&mut state, BOB, BEARS);

    bob_casts(&mut state, flare, ALTERNATIVE, None, bolt);
    if state.pending_decision.is_some() {
        assert_eq!(offered(&state), vec![trainer]);
        choose_objects(&mut state, BOB, &[trainer]);
    }
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bolt));
    assert!(graveyard(&state, BOB).contains(&trainer));
}

#[test]
fn whir_of_invention_puts_an_artifact_with_mana_value_x_or_less_onto_the_battlefield() {
    let mut state = game();
    let whir = in_hand(&mut state, ALICE, WHIR);
    let belcher = in_library(&mut state, ALICE, &[BELCHER, BEARS])[0];
    add_mana(&mut state, ALICE, ManaType::Blue, WHIR_X + WHIR_BLUE);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: whir,
            targets: Some(vec![]),
            x: Some(WHIR_X),
            improvise: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, BELCHER);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&belcher));
}

#[test]
fn waterlogged_teachings_finds_an_instant_or_a_card_with_flash() {
    let mut state = game();
    let teachings = in_hand(&mut state, ALICE, TEACHINGS);
    let found = in_library(&mut state, ALICE, &[SPECIMEN, BOLT, PREORDAIN, BLOOM]);
    add_mana(&mut state, ALICE, ManaType::Blue, TEACHINGS_MANA);

    cast_way(&mut state, ALICE, teachings, CastWay::Normal, vec![]);
    resolve(&mut state);
    assert_eq!(offered_names(&state), vec![BOLT, SPECIMEN, NOTHING]);
    choose_named(&mut state, ALICE, SPECIMEN);

    assert!(hand(&state, ALICE).contains(&found[0]));
}

#[test]
fn suppression_ray_taps_every_creature_the_target_player_controls() {
    let mut state = game();
    let ray = in_hand(&mut state, ALICE, RAY);
    let bears = [
        permanent(&mut state, BOB, BEARS),
        permanent(&mut state, BOB, BEARS),
    ];
    let mine = permanent(&mut state, ALICE, BEARS);
    add_mana(&mut state, ALICE, ManaType::Blue, RAY_MANA);

    cast_way(&mut state, ALICE, ray, CastWay::Normal, vec![player(BOB)]);
    resolve(&mut state);

    assert!(bears.iter().all(|bear| is_tapped(&state, *bear)));
    assert!(!is_tapped(&state, mine));
    assert!(state.pending_decision.is_none(), "no energy to pay");
}

#[test]
fn suppression_ray_puts_stun_counters_on_creatures_for_the_energy_paid() {
    let mut state = game();
    let ray = in_hand(&mut state, ALICE, RAY);
    let bears = permanent(&mut state, BOB, BEARS);
    state.get_player_mut(ALICE).unwrap().energy = ENERGY;
    add_mana(&mut state, ALICE, ManaType::Blue, RAY_MANA);

    cast_way(&mut state, ALICE, ray, CastWay::Normal, vec![player(BOB)]);
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(ENERGY));
    choose_objects(&mut state, ALICE, &[bears]);

    assert_eq!(state.objects[&bears].counter_count(&CounterType::Stun), 1);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn sea_gate_restoration_draws_one_more_than_the_hand_and_lifts_the_hand_limit() {
    let mut state = game();
    let sea_gate = in_hand(&mut state, ALICE, SEA_GATE);
    in_hand(&mut state, ALICE, BEARS);
    in_hand(&mut state, ALICE, BEARS);
    in_library(&mut state, ALICE, &[ISLAND; 5]);
    add_mana(&mut state, ALICE, ManaType::Blue, SEA_GATE_MANA);

    cast_way(&mut state, ALICE, sea_gate, CastWay::Normal, vec![]);
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 2 * HAND_BEFORE_SEA_GATE + 1);
    assert_eq!(library(&state, ALICE).len(), 5 - HAND_BEFORE_SEA_GATE - 1);
    assert_eq!(state.get_player(ALICE).unwrap().maximum_hand_size, None);
}

#[test]
fn flusterstorm_counters_an_instant_whose_controller_cannot_pay_one() {
    let mut state = game();
    let bolt = alice_casts_bolt(&mut state);
    let flusterstorm = in_hand(&mut state, BOB, FLUSTERSTORM);
    add_mana(&mut state, BOB, ManaType::Blue, 1);

    bob_casts(&mut state, flusterstorm, CastWay::Normal, None, bolt);
    resolve_all(&mut state);
    choose_objects(&mut state, BOB, &[bolt]);
    resolve_all(&mut state);

    assert!(graveyard(&state, ALICE).contains(&bolt));
}

#[test]
fn flusterstorm_cannot_target_a_creature_spell() {
    let mut state = game();
    let bears = alice_casts_bears(&mut state);
    let flusterstorm = in_hand(&mut state, BOB, FLUSTERSTORM);
    add_mana(&mut state, BOB, ManaType::Blue, 1);

    let cast = cast_spell_with(
        &mut state,
        BOB,
        CastRequest {
            object_id: flusterstorm,
            targets: Some(vec![object(bears)]),
            ..Default::default()
        },
    );

    assert!(cast.is_err());
}
