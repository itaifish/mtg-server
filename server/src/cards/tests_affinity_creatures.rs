use super::deck_affinity::drone;
use super::tests_affinity_support::{
    cast_way, choose, is_on_battlefield, plus_one_counters, resolve_all,
};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, custom_permanent, game, go_to_end_step, graveyard, hand,
    in_graveyard, in_hand, in_library, object, permanent, player, power_toughness, resolve,
    tokens_named, ALICE, BOB,
};
use crate::engine::actions::combat::{
    declare_blockers, ATTACKER_UNBLOCKABLE, BLOCKER_ONLY_BLOCKS_FLYERS,
};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::card::CardDefinition;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{BlockerInfo, DecisionAnswer};

const SACRIFICE_ABILITY: usize = 0;
const EMRY_ABILITY: usize = 0;
const WARP: CastWay = CastWay::Alternative(0);

// CR 702.43a: Ravager enters with one +1/+1 counter, grows when it
// sacrifices an artifact, and moves its counters when it dies.
#[test]
fn arcbound_ravager_enters_with_a_counter_and_eats_artifacts() {
    let mut state = game();
    let ravager = in_hand(&mut state, ALICE, "Arcbound Ravager");
    let crypt = permanent(&mut state, ALICE, "Tormod's Crypt");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    cast(&mut state, ALICE, ravager, vec![]).unwrap();
    resolve(&mut state);
    assert_eq!(power_toughness(&state, ravager), (1, 1));

    activate_ability(&mut state, ALICE, ravager, SACRIFICE_ABILITY, vec![], &[]).unwrap();
    choose(&mut state, ALICE, "Tormod's Crypt");
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&crypt));
    assert_eq!(power_toughness(&state, ravager), (2, 2));
}

#[test]
fn arcbound_ravager_modular_moves_its_counters_to_an_artifact_creature() {
    let mut state = game();
    let ravager = permanent(&mut state, ALICE, "Arcbound Ravager");
    state
        .objects
        .get_mut(&ravager)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 3);
    let emissary = permanent(&mut state, ALICE, "Pinnacle Emissary");

    activate_ability(&mut state, ALICE, ravager, SACRIFICE_ABILITY, vec![], &[]).unwrap();
    choose(&mut state, ALICE, "Arcbound Ravager");
    // The dies trigger has one legal target and goes on the stack at once.
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    resolve_all(&mut state);

    assert_eq!(plus_one_counters(&state, emissary), 3);
}

// CR 702.41a: affinity lowers the generic cost by one for each artifact.
#[test]
fn emry_costs_one_less_for_each_artifact_and_mills_four() {
    let mut state = game();
    permanent(&mut state, ALICE, "Tormod's Crypt");
    permanent(&mut state, ALICE, "Mishra's Bauble");
    in_library(&mut state, ALICE, &["Island"; 6]);
    let emry = in_hand(&mut state, ALICE, "Emry, Lurker of the Loch");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast(&mut state, ALICE, emry, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert!(is_on_battlefield(&state, emry));
    assert_eq!(graveyard(&state, ALICE).len(), 4);
}

#[test]
fn emry_lets_its_controller_cast_an_artifact_card_from_the_graveyard_this_turn() {
    let mut state = game();
    let emry = permanent(&mut state, ALICE, "Emry, Lurker of the Loch");
    let crypt = in_graveyard(&mut state, ALICE, "Tormod's Crypt");

    activate_ability(
        &mut state,
        ALICE,
        emry,
        EMRY_ABILITY,
        vec![object(crypt)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, crypt));
}

#[test]
fn emry_permission_ends_with_the_turn() {
    let mut state = game();
    let emry = permanent(&mut state, ALICE, "Emry, Lurker of the Loch");
    let crypt = in_graveyard(&mut state, ALICE, "Tormod's Crypt");
    activate_ability(
        &mut state,
        ALICE,
        emry,
        EMRY_ABILITY,
        vec![object(crypt)],
        &[],
    )
    .unwrap();
    resolve(&mut state);
    assert!(state.may_cast_from_graveyard(ALICE, crypt));

    go_to_end_step(&mut state);
    resolve(&mut state);

    assert!(!state.may_cast_from_graveyard(ALICE, crypt));
}

#[test]
fn pinnacle_emissary_makes_a_drone_for_each_artifact_spell() {
    let mut state = game();
    permanent(&mut state, ALICE, "Pinnacle Emissary");
    let bauble = in_hand(&mut state, ALICE, "Mishra's Bauble");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bauble, vec![]).unwrap();
    resolve_all(&mut state);
    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve_all(&mut state);

    let drones = tokens_named(&state, "Drone");
    assert_eq!(drones.len(), 1);
    let drone = state.effective_card(drones[0]).unwrap();
    assert!(drone.has_keyword(&Keyword::Flying));
    assert!(drone.has_keyword(&Keyword::CanBlockOnlyFlyers));
}

#[test]
fn a_drone_can_block_only_creatures_with_flying() {
    let mut state = game();
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let drone = custom_permanent(&mut state, BOB, CardDefinition::from(drone()));

    attack_bob(&mut state, &[bears]);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    let block = vec![BlockerInfo {
        object_id: drone,
        blocking: bears,
        removed: false,
    }];
    assert_illegal(
        declare_blockers(&mut state, BOB, block),
        BLOCKER_ONLY_BLOCKS_FLYERS,
    );
}

// CR 702.185a: a warped creature is exiled at the next end step, and its
// owner may cast it from exile on a later turn.
#[test]
fn pinnacle_emissary_warp_exiles_it_and_lets_it_be_cast_later() {
    let mut state = game();
    let emissary = in_hand(&mut state, ALICE, "Pinnacle Emissary");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast_way(&mut state, ALICE, emissary, WARP, vec![]);
    resolve(&mut state);
    assert!(is_on_battlefield(&state, emissary));

    go_to_end_step(&mut state);
    resolve(&mut state);
    assert!(state.exile.contains(&emissary));
    assert!(!state.may_cast_from_exile(ALICE, emissary));

    state.turn_number += 1;
    assert!(state.may_cast_from_exile(ALICE, emissary));
}

// CR 702.126a: each tapped artifact pays for {1}.
#[test]
fn kappa_cannoneer_can_be_paid_for_with_improvise() {
    let mut state = game();
    let artifacts: Vec<_> = (0..5)
        .map(|_| permanent(&mut state, ALICE, "Tormod's Crypt"))
        .collect();
    let kappa = in_hand(&mut state, ALICE, "Kappa Cannoneer");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);

    cast(&mut state, ALICE, kappa, vec![]).unwrap();
    let tapped = artifacts.iter().copied().map(object).collect();
    answer(&mut state, ALICE, DecisionAnswer::Objects(tapped));
    resolve_all(&mut state);

    assert!(is_on_battlefield(&state, kappa));
    assert!(artifacts.iter().all(|id| state.objects[id].tapped));
}

#[test]
fn kappa_cannoneer_grows_and_cant_be_blocked_when_an_artifact_enters() {
    let mut state = game();
    let kappa = permanent(&mut state, ALICE, "Kappa Cannoneer");
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");
    let blocker = permanent(&mut state, BOB, "Grizzly Bears");

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve_all(&mut state);
    assert_eq!(power_toughness(&state, kappa), (5, 5));

    attack_bob(&mut state, &[kappa]);
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    let block = vec![BlockerInfo {
        object_id: blocker,
        blocking: kappa,
        removed: false,
    }];
    assert_illegal(
        declare_blockers(&mut state, BOB, block),
        ATTACKER_UNBLOCKABLE,
    );
}

// CR 702.21a: ward counters an opponent's spell that targets the
// permanent unless that player pays.
#[test]
fn kappa_cannoneer_ward_counters_a_spell_whose_caster_cannot_pay() {
    let mut state = game();
    let kappa = permanent(&mut state, ALICE, "Kappa Cannoneer");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    state.priority_index = 1;

    cast(&mut state, BOB, bolt, vec![object(kappa)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bolt));
    assert!(state.stack.is_empty());
    assert_eq!(state.objects[&kappa].damage_marked, 0);
}

#[test]
fn kappa_cannoneer_ward_lets_a_caster_who_pays_keep_the_spell() {
    let mut state = game();
    let kappa = permanent(&mut state, ALICE, "Kappa Cannoneer");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    for _ in 0..4 {
        permanent(&mut state, BOB, "Mountain");
    }
    add_mana(&mut state, BOB, ManaType::Red, 1);
    state.priority_index = 1;

    cast(&mut state, BOB, bolt, vec![object(kappa)]).unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::YesNo(true));
    resolve(&mut state);

    assert_eq!(state.objects[&kappa].damage_marked, 3);
}

#[test]
fn ward_does_not_trigger_on_its_controllers_spells() {
    let mut state = game();
    let kappa = permanent(&mut state, ALICE, "Kappa Cannoneer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(kappa)]).unwrap();

    assert_eq!(state.stack.len(), 1);
}

#[test]
fn krang_draws_up_to_four_and_counts_other_artifacts() {
    let mut state = game();
    for _ in 0..3 {
        permanent(&mut state, ALICE, "Tormod's Crypt");
    }
    in_library(&mut state, ALICE, &["Island"; 5]);
    let krang = in_hand(&mut state, ALICE, "Krang, Master Mind");
    in_hand(&mut state, ALICE, "Island");
    add_mana(&mut state, ALICE, ManaType::Blue, 5);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: krang,
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve_all(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 4);
    assert_eq!(power_toughness(&state, krang), (4, 4));
}
