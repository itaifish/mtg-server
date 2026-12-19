use super::tests_affinity_support::paid;
use super::tests_living_end_support::{choose_named, resolve_top};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    object, permanent, player, power_toughness, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with, check_state_and_triggers};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const FIRST_ABILITY: usize = 0;
const SECOND_ABILITY: usize = 1;

fn activate(
    state: &mut GameState,
    source: ObjectId,
    index: usize,
    targets: Vec<ObjectId>,
    payment: &[SymbolPayment],
) {
    let targets = targets.into_iter().map(object).collect();
    activate_ability(state, ALICE, source, index, targets, payment).unwrap();
}

fn settle(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        resolve_top(state);
    }
}

#[test]
fn colossal_skyturtle_channels_to_regrow_a_card_or_bounce_a_creature() {
    let mut state = game();
    let turtle = in_hand(&mut state, ALICE, "Colossal Skyturtle");
    let dead = in_graveyard(&mut state, ALICE, "Living End");
    add_mana(&mut state, ALICE, ManaType::Green, 3);
    activate(
        &mut state,
        turtle,
        FIRST_ABILITY,
        vec![dead],
        &[paid(ManaType::Green, 2), paid(ManaType::Green, 1)],
    );
    resolve(&mut state);
    assert!(hand(&state, ALICE).contains(&dead));
    assert!(graveyard(&state, ALICE).contains(&turtle));

    let turtle = in_hand(&mut state, ALICE, "Colossal Skyturtle");
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    activate(
        &mut state,
        turtle,
        SECOND_ABILITY,
        vec![bear],
        &[paid(ManaType::Blue, 1), paid(ManaType::Blue, 1)],
    );
    resolve(&mut state);
    assert!(hand(&state, BOB).contains(&bear));
}

#[test]
fn colossal_skyturtle_is_a_flying_enchantment_creature_with_ward() {
    let mut state = game();
    let turtle = permanent(&mut state, ALICE, "Colossal Skyturtle");
    assert!(state.has_effective_keyword(turtle, &Keyword::Flying));
    assert!(state.has_effective_keyword(turtle, &Keyword::Ward(2)));
    assert_eq!(power_toughness(&state, turtle), (6, 5));
}

#[test]
fn endurance_puts_the_target_players_graveyard_on_the_bottom() {
    let mut state = game();
    let endurance = in_hand(&mut state, ALICE, "Endurance");
    let dead = in_graveyard(&mut state, BOB, "Grizzly Bears");
    let top = in_library(&mut state, BOB, &["Island"])[0];
    add_mana(&mut state, ALICE, ManaType::Green, 3);
    cast(&mut state, ALICE, endurance, vec![]).unwrap();
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![player(BOB)]),
        );
    }
    settle(&mut state);

    assert!(graveyard(&state, BOB).is_empty());
    assert_eq!(state.player_zones[BOB].library, vec![dead, top]);
    assert!(state.has_effective_keyword(endurance, &Keyword::Reach));
}

#[test]
fn generous_ent_makes_food_and_forestcycles_for_a_forest_card() {
    let mut state = game();
    let ent = in_hand(&mut state, ALICE, "Generous Ent");
    let pool = in_library(&mut state, ALICE, &["Breeding Pool", "Island"])[0];
    add_mana(&mut state, ALICE, ManaType::Green, 1);
    activate(
        &mut state,
        ent,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Green, 1)],
    );
    resolve(&mut state);
    if state.pending_decision.is_some() {
        choose_named(&mut state, ALICE, "Breeding Pool");
    }
    assert!(hand(&state, ALICE).contains(&pool));

    let ent = in_hand(&mut state, ALICE, "Generous Ent");
    add_mana(&mut state, ALICE, ManaType::Green, 6);
    cast(&mut state, ALICE, ent, vec![]).unwrap();
    settle(&mut state);
    assert_eq!(tokens_named(&state, "Food").len(), 1);
}

#[test]
fn oliphaunt_mountaincycles_and_pumps_another_attacker() {
    let mut state = game();
    let oliphaunt = in_hand(&mut state, ALICE, "Oliphaunt");
    let ground = in_library(&mut state, ALICE, &["Stomping Ground"])[0];
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    activate(
        &mut state,
        oliphaunt,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Red, 1)],
    );
    resolve(&mut state);
    if state.pending_decision.is_some() {
        choose_named(&mut state, ALICE, "Stomping Ground");
    }
    assert!(hand(&state, ALICE).contains(&ground));

    let oliphaunt = permanent(&mut state, ALICE, "Oliphaunt");
    let bear = permanent(&mut state, ALICE, "Grizzly Bears");
    attack_bob(&mut state, &[oliphaunt, bear]);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(bear)]),
        );
    }
    resolve(&mut state);
    assert_eq!(power_toughness(&state, bear), (4, 2));
    assert!(state.has_effective_keyword(bear, &Keyword::Trample));
}

#[test]
fn seasoned_cryomancer_stuns_one_creature_for_each_nonland_card_discarded() {
    let mut state = game();
    let cryomancer = in_hand(&mut state, ALICE, "Seasoned Cryomancer");
    let drawn = in_library(&mut state, ALICE, &["Living End", "Forest"]);
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    cast(&mut state, ALICE, cryomancer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    // The hand held only the two drawn cards, so both were discarded.
    assert!(graveyard(&state, ALICE).contains(&drawn[0]));
    check_state_and_triggers(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(bear)]),
        );
    }
    resolve(&mut state);

    assert!(state.objects[&bear].tapped);
    assert_eq!(state.objects[&bear].counter_count(&CounterType::Stun), 1);
}

#[test]
fn seasoned_cryomancer_draws_two_when_exiled_from_the_graveyard() {
    let mut state = game();
    let cryomancer = in_graveyard(&mut state, ALICE, "Seasoned Cryomancer");
    in_library(&mut state, ALICE, &["Island", "Forest"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 5);
    activate(
        &mut state,
        cryomancer,
        FIRST_ABILITY,
        vec![],
        &[
            paid(ManaType::Blue, 3),
            paid(ManaType::Blue, 1),
            paid(ManaType::Blue, 1),
        ],
    );
    resolve(&mut state);
    assert!(state.exile.contains(&cryomancer));
    assert_eq!(hand(&state, ALICE).len(), 2);
}

#[test]
fn striped_riverwinder_cycles_for_blue_and_has_hexproof() {
    let mut state = game();
    let serpent = in_hand(&mut state, ALICE, "Striped Riverwinder");
    let top = in_library(&mut state, ALICE, &["Island"])[0];
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    activate(
        &mut state,
        serpent,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Blue, 1)],
    );
    resolve(&mut state);
    assert_eq!(hand(&state, ALICE), vec![top]);
    let serpent = permanent(&mut state, ALICE, "Striped Riverwinder");
    assert!(state.has_effective_keyword(serpent, &Keyword::Hexproof));
}

#[test]
fn waker_of_waves_shrinks_opposing_creatures_and_digs_from_the_hand() {
    let mut state = game();
    permanent(&mut state, ALICE, "Waker of Waves");
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    assert_eq!(power_toughness(&state, bear), (1, 2));

    let waker = in_hand(&mut state, ALICE, "Waker of Waves");
    let looked = in_library(&mut state, ALICE, &["Forest", "Living End"]);
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    activate(
        &mut state,
        waker,
        FIRST_ABILITY,
        vec![],
        &[paid(ManaType::Blue, 1), paid(ManaType::Blue, 1)],
    );
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Living End");
    assert!(hand(&state, ALICE).contains(&looked[1]));
    assert!(graveyard(&state, ALICE).contains(&looked[0]));
}

fn cast_wistfulness(state: &mut GameState, mana: ManaType) -> ObjectId {
    let wistfulness = in_hand(state, ALICE, "Wistfulness");
    add_mana(state, ALICE, mana, 5);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: wistfulness,
            targets: Some(vec![]),
            way: Some(CastWay::Normal),
            payment: Some(vec![paid(mana, 3), paid(mana, 1), paid(mana, 1)]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(state);
    wistfulness
}

#[test]
fn wistfulness_cast_with_green_exiles_an_artifact() {
    let mut state = game();
    let relic = permanent(&mut state, BOB, "Relic of Progenitus");
    cast_wistfulness(&mut state, ManaType::Green);
    check_state_and_triggers(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(relic)]),
        );
    }
    settle(&mut state);
    assert!(state.exile.contains(&relic));
}

#[test]
fn wistfulness_cast_with_blue_draws_two_and_discards_one() {
    let mut state = game();
    let relic = permanent(&mut state, BOB, "Relic of Progenitus");
    in_library(&mut state, ALICE, &["Island", "Forest"]);
    cast_wistfulness(&mut state, ManaType::Blue);
    check_state_and_triggers(&mut state);
    while state.pending_decision.is_some() || !state.stack.is_empty() {
        if let Some(decision) = state.pending_decision.clone() {
            let DecisionKind::ChooseObjects { legal, .. } = decision.kind else {
                panic!("an unexpected question: {decision:?}");
            };
            let pick = if legal.contains(&object(relic)) {
                object(relic)
            } else {
                legal[0].clone()
            };
            answer(&mut state, ALICE, DecisionAnswer::Objects(vec![pick]));
        } else {
            resolve_top(&mut state);
        }
    }
    assert!(
        state.battlefield.contains(&relic),
        "no green mana was spent"
    );
    assert_eq!(hand(&state, ALICE).len(), 1);
}

// CR 109.2: the rule names permanents, so cycling from the hand still works.
#[test]
fn clarion_conqueror_stops_permanent_abilities_but_not_cycling() {
    let mut state = game();
    permanent(&mut state, BOB, "Clarion Conqueror");
    let relic = permanent(&mut state, ALICE, "Relic of Progenitus");
    let blocked = activate_ability(
        &mut state,
        ALICE,
        relic,
        FIRST_ABILITY,
        vec![player(BOB)],
        &[],
    );
    assert!(blocked.is_err());

    let wraith = in_hand(&mut state, ALICE, "Street Wraith");
    in_library(&mut state, ALICE, &["Island"]);
    activate(&mut state, wraith, FIRST_ABILITY, vec![], &[]);
    assert!(graveyard(&state, ALICE).contains(&wraith));
}

// CR 603.3d: "up to that many" lets the trigger take fewer targets.
#[test]
fn seasoned_cryomancer_may_stun_fewer_creatures_than_it_could() {
    let mut state = game();
    let cryomancer = in_hand(&mut state, ALICE, "Seasoned Cryomancer");
    in_library(&mut state, ALICE, &["Living End", "Subtlety"]);
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    cast(&mut state, ALICE, cryomancer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    check_state_and_triggers(&mut state);
    let Some(DecisionKind::ChooseObjects {
        max, allow_repeats, ..
    }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("the stun trigger asks for targets");
    };
    assert_eq!(max, 2);
    assert!(!allow_repeats, "CR 115.3: the targets differ");
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve(&mut state);

    assert_eq!(state.objects[&bear].counter_count(&CounterType::Stun), 1);
}
