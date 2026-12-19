use super::tests_audit_interactions_support::{
    cast_cost, cast_way, chalice, in_zone, ragavan_steals, DASH, STARTING_LIFE,
};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_hand, in_library, life, object,
    permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::legality::castable_ways;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{cast_spell_with, check_state_and_triggers, pass_priority};
use crate::engine::triggers::process_pending_triggers;
use crate::game::casting::CastRequest;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind};
use crate::game::zone::ZoneType;

// CR 202.3, 702.109a: dash is an alternative cost, so the mana value stays 1.
#[test]
fn chalice_at_one_counters_a_dashed_ragavan() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));
}

#[test]
fn chalice_at_one_lets_ajani_resolve() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    assert_eq!(state.stack.len(), 1);
    resolve(&mut state);

    assert!(state.battlefield.contains(&ajani));
}

#[test]
fn chalice_counters_a_card_cast_from_ragavans_exile() {
    let mut state = game();
    chalice(&mut state, BOB, 1);
    let (_ragavan, bolt) = ragavan_steals(&mut state, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 2);
    assert_eq!(graveyard(&state, BOB), [bolt]);
}

// CR 202.3e: X is 1 on the stack, so Walking Ballista has mana value 2.
#[test]
fn chalice_at_two_counters_walking_ballista_for_x_one() {
    let mut state = game();
    chalice(&mut state, BOB, 2);
    let ballista = in_hand(&mut state, ALICE, "Walking Ballista");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ballista,
            targets: Some(vec![]),
            x: Some(1),
            payment: Some(vec![
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
            ]),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(state.stack.len(), 2);
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, ballista), Some(ZoneType::Graveyard));
}

#[test]
fn chalice_at_zero_counters_tormods_crypt() {
    let mut state = game();
    chalice(&mut state, BOB, 0);
    let crypt = in_hand(&mut state, ALICE, "Tormod's Crypt");

    cast(&mut state, ALICE, crypt, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, crypt), Some(ZoneType::Graveyard));
}

// CR 107.4f, 202.3: Phyrexian mana counts toward mana value however it is paid.
#[test]
fn chalice_at_three_counters_dismember_paid_with_life() {
    let mut state = game();
    chalice(&mut state, ALICE, 3);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let dismember = in_hand(&mut state, BOB, "Dismember");
    add_mana(&mut state, BOB, ManaType::Colorless, 1);
    pass_priority(&mut state, ALICE).unwrap();

    cast(&mut state, BOB, dismember, vec![object(bears)]).unwrap();
    assert_eq!(life(&state, BOB), STARTING_LIFE - 4);
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert_eq!(graveyard(&state, BOB), [dismember]);
}

// CR 601.2f: Trinisphere applies after other cost changes.
#[test]
fn trinisphere_makes_galvanic_discharge_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_eq!(cast_cost(&state, ALICE, discharge), ["{R}", "{2}"]);
    assert_illegal(
        cast(&mut state, ALICE, discharge, vec![object(bears)]),
        NOT_ENOUGH_MANA,
    );
}

#[test]
fn trinisphere_makes_a_dashed_ragavan_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    assert_illegal(cast_way(&mut state, ALICE, ragavan, DASH), NOT_ENOUGH_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    assert!(state.get_player(ALICE).unwrap().mana_pool.is_empty());
}

#[test]
fn trinisphere_makes_kozileks_command_for_zero_cost_three() {
    let mut state = game();
    permanent(&mut state, BOB, "Trinisphere");
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");

    assert_eq!(
        cast_cost(&state, ALICE, command),
        ["{X}", "{C}", "{C}", "{1}"]
    );
}

// CR 101.2: Voice of Victory's prohibition beats an instant's permission.
#[test]
fn voice_of_victory_stops_dismember_and_kozileks_command_on_its_controllers_turn() {
    let mut state = game();
    permanent(&mut state, ALICE, "Voice of Victory");
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let dismember = in_hand(&mut state, BOB, "Dismember");
    let command = in_hand(&mut state, BOB, "Kozilek's Command");
    add_mana(&mut state, BOB, ManaType::Colorless, 4);
    pass_priority(&mut state, ALICE).unwrap();

    assert!(castable_ways(&state, BOB, dismember).is_err());
    assert!(castable_ways(&state, BOB, command).is_err());
    assert!(cast(&mut state, BOB, dismember, vec![object(bears)]).is_err());
}

// CR 603.2c: "whenever you attack" triggers once per combat.
#[test]
fn guide_of_souls_triggers_once_when_two_creatures_attack() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let first = permanent(&mut state, ALICE, "Savannah Lions");
    let second = permanent(&mut state, ALICE, "Grizzly Bears");
    state.get_player_mut(ALICE).unwrap().energy = 6;

    attack_bob(&mut state, &[first, second]);
    process_pending_triggers(&mut state);

    assert_eq!(state.stack.len(), 1);
}

// CR 702.181a: the Warrior tokens enter, so Guide of Souls triggers for each.
#[test]
fn mobilized_warriors_trigger_guide_of_souls() {
    let mut state = game();
    permanent(&mut state, ALICE, "Guide of Souls");
    let voice = permanent(&mut state, ALICE, "Voice of Victory");

    attack_bob(&mut state, &[voice]);
    while !state.stack.is_empty() || state.pending_decision.is_some() {
        if let Some(DecisionKind::OrderObjects { objects }) = state
            .pending_decision
            .as_ref()
            .map(|decision| &decision.kind)
        {
            let order = DecisionAnswer::Order(objects.clone());
            answer(&mut state, ALICE, order);
        } else if state.pending_decision.is_some() {
            answer(&mut state, ALICE, DecisionAnswer::YesNo(false));
        } else {
            resolve(&mut state);
        }
    }

    assert_eq!(tokens_named(&state, "Warrior").len(), 2);
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 2);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 2);
}

// Torpor Orb stops abilities of other permanents that a creature entering
// would trigger, too.
#[test]
fn torpor_orb_stops_guide_of_souls_from_triggering() {
    let mut state = game();
    permanent(&mut state, BOB, "Torpor Orb");
    permanent(&mut state, ALICE, "Guide of Souls");
    let lions = in_hand(&mut state, ALICE, "Savannah Lions");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast(&mut state, ALICE, lions, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(state.get_player(ALICE).unwrap().energy, 0);
}

#[test]
fn torpor_orb_stops_seasoned_pyromancer_from_triggering() {
    let mut state = game();
    permanent(&mut state, BOB, "Torpor Orb");
    let pyromancer = in_hand(&mut state, ALICE, "Seasoned Pyromancer");
    in_hand(&mut state, ALICE, "Lightning Bolt");
    in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, pyromancer, vec![]).unwrap();
    resolve(&mut state);

    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(hand(&state, ALICE).len(), 2);
}

#[test]
fn torpor_orb_stops_thought_knot_seers_etb_but_not_its_leave_trigger() {
    let mut state = game();
    permanent(&mut state, ALICE, "Torpor Orb");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    assert!(state.stack.is_empty());
    assert!(hand(&state, BOB).contains(&bolt));

    state.send_to_graveyard(seer);
    check_state_and_triggers(&mut state);
    resolve(&mut state);
    assert!(hand(&state, BOB).contains(&forest));
}
