use super::tests_affinity_support::{choose, is_on_battlefield, resolve_all};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, answer, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind};

const SPELLBOMB_EXILE: usize = 0;
const STARTING_LIFE: i32 = 20;

#[test]
fn thoughtseize_takes_a_nonland_card_and_costs_two_life() {
    let mut state = game();
    let thoughtseize = in_hand(&mut state, ALICE, "Thoughtseize");
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let swamp = in_hand(&mut state, BOB, "Swamp");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, thoughtseize, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a choice from the revealed hand");
    };
    assert_eq!(legal, &vec![object(bolt)]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bolt)]),
    );

    assert!(graveyard(&state, BOB).contains(&bolt));
    assert_eq!(hand(&state, BOB), vec![swamp]);
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
}

#[test]
fn fatal_push_destroys_a_creature_with_mana_value_two_or_less() {
    let mut state = game();
    let push = in_hand(&mut state, ALICE, "Fatal Push");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, push, vec![object(guide)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&guide));
}

#[test]
fn fatal_push_without_revolt_leaves_a_creature_with_mana_value_three() {
    let mut state = game();
    let push = in_hand(&mut state, ALICE, "Fatal Push");
    let pyromancer = permanent(&mut state, BOB, "Seasoned Pyromancer");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, push, vec![object(pyromancer)]).unwrap();
    resolve(&mut state);

    assert!(is_on_battlefield(&state, pyromancer));
    assert!(graveyard(&state, ALICE).contains(&push));
}

// Revolt: a fetch land that was sacrificed this turn left the battlefield
// under Alice's control.
#[test]
fn fatal_push_with_revolt_destroys_a_creature_with_mana_value_three() {
    let mut state = game();
    let push = in_hand(&mut state, ALICE, "Fatal Push");
    let mire = permanent(&mut state, ALICE, "Bloodstained Mire");
    in_library(&mut state, ALICE, &["Swamp"]);
    let pyromancer = permanent(&mut state, BOB, "Seasoned Pyromancer");
    activate_ability(&mut state, ALICE, mire, 0, vec![], &[]).unwrap();
    settle(&mut state);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, push, vec![object(pyromancer)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&pyromancer));
}

#[test]
fn glistening_deluge_shrinks_white_creatures_by_three() {
    let mut state = game();
    let deluge = in_hand(&mut state, ALICE, "Glistening Deluge");
    let pyromancer = permanent(&mut state, BOB, "Seasoned Pyromancer");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let piker = permanent(&mut state, ALICE, "Goblin Piker");
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    cast(&mut state, ALICE, deluge, vec![]).unwrap();
    resolve(&mut state);

    assert_eq!(power_toughness(&state, pyromancer), (1, 1));
    assert!(graveyard(&state, ALICE).contains(&piker));
    assert!(graveyard(&state, BOB).contains(&guide));
}

#[test]
fn end_of_the_hunt_exiles_the_permanent_with_the_greatest_mana_value() {
    let mut state = game();
    let hunt = in_hand(&mut state, ALICE, "End of the Hunt");
    let guide = permanent(&mut state, BOB, "Guide of Souls");
    let pyromancer = permanent(&mut state, BOB, "Seasoned Pyromancer");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, hunt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&pyromancer));
    assert!(is_on_battlefield(&state, guide));
}

#[test]
fn end_of_the_hunt_lets_the_opponent_choose_between_tied_permanents() {
    let mut state = game();
    let hunt = in_hand(&mut state, ALICE, "End of the Hunt");
    let pyromancer = permanent(&mut state, BOB, "Seasoned Pyromancer");
    let kirk = permanent(&mut state, BOB, "Captain James T. Kirk");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, hunt, vec![player(BOB)]).unwrap();
    resolve(&mut state);
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    choose(&mut state, BOB, "Captain James T. Kirk");

    assert!(state.exile.contains(&kirk));
    assert!(is_on_battlefield(&state, pyromancer));
}

#[test]
fn end_of_the_hunt_cannot_target_its_controller() {
    let mut state = game();
    let hunt = in_hand(&mut state, ALICE, "End of the Hunt");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    assert!(cast(&mut state, ALICE, hunt, vec![player(ALICE)]).is_err());
}

#[test]
fn meltdown_destroys_each_artifact_with_mana_value_x_or_less() {
    let mut state = game();
    let meltdown = in_hand(&mut state, ALICE, "Meltdown");
    let bauble = permanent(&mut state, BOB, "Mishra's Bauble");
    let spellbomb = permanent(&mut state, BOB, "Nihil Spellbomb");
    let brain = permanent(&mut state, BOB, "The Stone Brain");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: meltdown,
            targets: Some(vec![]),
            x: Some(1),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bauble));
    assert!(graveyard(&state, BOB).contains(&spellbomb));
    assert!(is_on_battlefield(&state, brain));
}

#[test]
fn nihil_spellbomb_exiles_a_graveyard_and_draws_for_black_mana() {
    let mut state = game();
    let spellbomb = permanent(&mut state, ALICE, "Nihil Spellbomb");
    let bolt = in_graveyard(&mut state, BOB, "Lightning Bolt");
    let top = in_library(&mut state, ALICE, &["Swamp"])[0];
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    activate_ability(
        &mut state,
        ALICE,
        spellbomb,
        SPELLBOMB_EXILE,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    // The draw trigger is on top of the exile ability.
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    assert!(hand(&state, ALICE).contains(&top));
    resolve_all(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(graveyard(&state, ALICE).contains(&spellbomb));
}

#[test]
fn nihil_spellbomb_asks_nothing_when_the_mana_is_not_there() {
    let mut state = game();
    let spellbomb = permanent(&mut state, ALICE, "Nihil Spellbomb");
    in_library(&mut state, ALICE, &["Swamp"]);

    activate_ability(
        &mut state,
        ALICE,
        spellbomb,
        SPELLBOMB_EXILE,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve_all(&mut state);

    assert!(state.pending_decision.is_none());
    assert!(hand(&state, ALICE).is_empty());
}
