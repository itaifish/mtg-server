use super::tests_audit_interactions_support::{
    cast_way, chalice, in_zone, payment, BOMBARDMENT, DASH, STARTING_LIFE,
};
use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, go_to_end_step, graveyard, hand, in_hand, in_library,
    life, object, permanent, player, resolve, tokens_named, ALICE, BOB,
};
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, check_state_and_triggers,
    pass_priority,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::ObjectId;
use crate::game::casting::CastRequest;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

// CR 702.109a: dash returns "the permanent this spell becomes"; a dead
// Ragavan stays in the graveyard.
#[test]
fn a_dashed_ragavan_that_died_stays_in_the_graveyard() {
    let mut state = game();
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 3);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
    resolve(&mut state);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    cast(&mut state, ALICE, bolt, vec![object(ragavan)]).unwrap();
    resolve(&mut state);
    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));

    go_to_end_step(&mut state);
    while !state.stack.is_empty() {
        resolve(&mut state);
    }

    assert_eq!(in_zone(&state, ragavan), Some(ZoneType::Graveyard));
}

#[test]
fn thought_knot_seer_dying_makes_the_opponent_draw() {
    let mut state = game();
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    in_library(&mut state, ALICE, &["Plains"]);
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    let discharge = in_hand(&mut state, ALICE, "Galvanic Discharge");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    cast(&mut state, ALICE, bolt, vec![object(seer)]).unwrap();
    resolve(&mut state);
    cast(&mut state, ALICE, discharge, vec![object(seer)]).unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(1));
    process_pending_triggers(&mut state);
    resolve(&mut state);

    assert_eq!(in_zone(&state, seer), Some(ZoneType::Graveyard));
    assert!(hand(&state, ALICE).len() == 1);
    assert!(!hand(&state, BOB).contains(&forest));
}

#[test]
fn celestial_purge_cannot_target_thought_knot_seer() {
    let mut state = game();
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let purge = in_hand(&mut state, ALICE, "Celestial Purge");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    assert!(cast(&mut state, ALICE, purge, vec![object(seer)]).is_err());
}

#[test]
fn thought_knot_seer_finds_nothing_in_a_hand_of_lands() {
    let mut state = game();
    let plains = in_hand(&mut state, BOB, "Plains");
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, seer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    }

    assert!(state.pending_decision.is_none());
    assert!(hand(&state, BOB).contains(&plains));
}

// CR 107.4c: {C} can be paid only with colorless mana.
#[test]
fn kozileks_command_colorless_symbols_reject_red_mana() {
    let mut state = game();
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 4);

    let result = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(vec![0, 2]),
            targets: Some(vec![player(ALICE), object(bears)]),
            x: Some(2),
            ..Default::default()
        },
    );

    assert_illegal(result, NOT_ENOUGH_MANA);
}

// CR 700.4, 614.6: a creature exiled instead of going to the graveyard
// never dies.
#[test]
fn rest_in_peace_stops_ajanis_transform() {
    let mut state = game();
    permanent(&mut state, ALICE, "Rest in Peace");
    let ajani = permanent(&mut state, ALICE, "Ajani, Nacatl Pariah");
    let cat = permanent(&mut state, ALICE, "Savannah Lions");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![object(cat)]).unwrap();
    resolve(&mut state);
    process_pending_triggers(&mut state);

    assert!(state.exile.contains(&cat));
    assert!(state.stack.is_empty());
    assert!(state.pending_decision.is_none());
    assert_eq!(
        state.objects[&ajani].definition.name,
        "Ajani, Nacatl Pariah"
    );
}

#[test]
fn goblin_bombardment_sacrificing_a_cat_token_offers_ajanis_transform() {
    let mut state = game();
    let bombardment = permanent(&mut state, ALICE, "Goblin Bombardment");
    let ajani = in_hand(&mut state, ALICE, "Ajani, Nacatl Pariah");
    add_mana(&mut state, ALICE, ManaType::White, 2);
    cast(&mut state, ALICE, ajani, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    let token = tokens_named(&state, "Cat Warrior")[0];

    activate_ability(
        &mut state,
        ALICE,
        bombardment,
        BOMBARDMENT,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the sacrifice choice");
    };
    let token_index = options
        .iter()
        .position(|option| option.contains("Cat Warrior"))
        .unwrap_or_else(|| panic!("no Cat Warrior in {options:?}")) as u32;
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![token_index]));
    process_pending_triggers(&mut state);
    while state.pending_decision.is_none() && !state.stack.is_empty() {
        resolve(&mut state);
    }
    assert!(!state.battlefield.contains(&token));

    assert_eq!(
        state.pending_decision.as_ref().map(|d| d.kind.clone()),
        Some(DecisionKind::YesNo)
    );
    answer(&mut state, ALICE, DecisionAnswer::YesNo(true));
    assert_eq!(
        state.objects[&ajani].definition.name,
        "Ajani, Nacatl Avenger"
    );
}

#[test]
fn wrath_of_the_skies_for_zero_pays_stored_energy() {
    let mut state = game();
    state.get_player_mut(ALICE).unwrap().energy = 2;
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let seer = permanent(&mut state, BOB, "Thought-Knot Seer");
    let wrath = in_hand(&mut state, ALICE, "Wrath of the Skies");
    add_mana(&mut state, ALICE, ManaType::White, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wrath,
            targets: Some(vec![]),
            x: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Number(2));

    assert_eq!(in_zone(&state, stone), Some(ZoneType::Graveyard));
    assert!(state.battlefield.contains(&seer));
}

// CR 202.3e: Chalice of the Void has mana value 0 on the battlefield.
#[test]
fn prismatic_ending_exiles_chalice_with_one_color() {
    let mut state = game();
    let chalice = chalice(&mut state, BOB, 3);
    let ending = in_hand(&mut state, ALICE, "Prismatic Ending");
    add_mana(&mut state, ALICE, ManaType::White, 1);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ending,
            targets: Some(vec![object(chalice)]),
            x: Some(0),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&chalice));
}

#[test]
fn disruptor_flute_naming_ragavan_taxes_its_dash_cost() {
    let mut state = game();
    let flute = in_hand(&mut state, BOB, "Disruptor Flute");
    add_mana(&mut state, BOB, ManaType::Colorless, 2);
    pass_priority(&mut state, ALICE).unwrap();
    cast_spell_with(
        &mut state,
        BOB,
        CastRequest {
            object_id: flute,
            payment: Some(payment(ManaType::Colorless, 2)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    while state.pending_decision.is_none() {
        resolve(&mut state);
    }
    let index = match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == "Ragavan, Nimble Pilferer")
            .unwrap() as u32,
        other => panic!("expected a name choice, got {other:?}"),
    };
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![index]));
    while !state.stack.is_empty() {
        resolve(&mut state);
    }
    let ragavan = in_hand(&mut state, ALICE, "Ragavan, Nimble Pilferer");
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    assert_illegal(cast_way(&mut state, ALICE, ragavan, DASH), NOT_ENOUGH_MANA);
    add_mana(&mut state, ALICE, ManaType::Colorless, 3);
    cast_way(&mut state, ALICE, ragavan, DASH).unwrap();
}

// CR 701.9b: discard as many as you can, then still draw two.
#[test]
fn seasoned_pyromancer_with_one_card_discards_it_and_draws_two() {
    let mut state = game();
    let pyromancer = in_hand(&mut state, ALICE, "Seasoned Pyromancer");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    in_library(&mut state, ALICE, &["Mountain", "Plains"]);
    add_mana(&mut state, ALICE, ManaType::Red, 3);

    cast(&mut state, ALICE, pyromancer, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(bolt)]),
        );
    }

    assert_eq!(graveyard(&state, ALICE), [bolt]);
    assert_eq!(hand(&state, ALICE).len(), 2);
    assert_eq!(tokens_named(&state, "Elemental").len(), 1);
}

// CR 702.181a, 506.3: tokens put onto the battlefield attacking were never
// declared as attackers, so Ensnaring Bridge does not remove them.
#[test]
fn ensnaring_bridge_does_not_stop_mobilized_warriors() {
    let mut state = game();
    permanent(&mut state, BOB, "Ensnaring Bridge");
    in_hand(&mut state, BOB, "Plains");
    let voice = permanent(&mut state, ALICE, "Voice of Victory");

    attack_bob(&mut state, &[voice]);
    resolve(&mut state);

    let warriors = tokens_named(&state, "Warrior");
    assert_eq!(warriors.len(), 2);
    let combat = state.combat.as_ref().unwrap();
    assert_eq!(combat.attackers.len(), 3);
}

// Glaring Fleshraker: an Eldrazi Spawn is a colorless creature entering.
#[test]
fn glaring_fleshraker_pings_when_its_spawn_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, "Glaring Fleshraker");
    let karn = in_hand(&mut state, ALICE, "Karn, the Great Creator");
    add_mana(&mut state, ALICE, ManaType::Colorless, 4);

    cast(&mut state, ALICE, karn, vec![]).unwrap();
    resolve(&mut state);
    resolve(&mut state);

    assert_eq!(tokens_named(&state, "Eldrazi Spawn").len(), 1);
    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn karn_does_not_stop_his_controllers_walking_ballista() {
    let mut state = game();
    permanent(&mut state, ALICE, "Karn, the Great Creator");
    let ballista = permanent(&mut state, ALICE, "Walking Ballista");
    state
        .objects
        .get_mut(&ballista)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);

    activate_ability(&mut state, ALICE, ballista, 1, vec![player(BOB)], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
}

#[test]
fn karn_stops_an_opponents_walking_ballista() {
    let mut state = game();
    permanent(&mut state, BOB, "Karn, the Great Creator");
    let ballista = permanent(&mut state, ALICE, "Walking Ballista");
    state
        .objects
        .get_mut(&ballista)
        .unwrap()
        .add_counters(CounterType::plus_one_plus_one(), 1);

    assert!(activate_ability(&mut state, ALICE, ballista, 1, vec![player(BOB)], &[]).is_err());
}

const KARN_MINUS_TWO: usize = 1;
const KARN_WISH_TARGETS: [&str; 12] = [
    "Walking Ballista",
    "Disruptor Flute",
    "The Filigree Sylex",
    "Extinguisher Battleship",
    "Grafdigger's Cage",
    "Sundering Titan",
    "Liquimetal Coating",
    "Ensnaring Bridge",
    "The Stone Brain",
    "Tormod's Crypt",
    "Torpor Orb",
    "Trinisphere",
];

fn sideboard_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = in_library(state, owner, &[name])[0];
    let zones = state.player_zones.get_mut(owner).unwrap();
    zones.library.retain(|card| *card != id);
    zones.sideboard.insert(id);
    id
}

#[test]
fn karn_minus_two_offers_every_sideboard_artifact_and_nothing_else() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let artifacts: Vec<ObjectId> = KARN_WISH_TARGETS
        .iter()
        .map(|name| sideboard_card(&mut state, ALICE, name))
        .collect();
    let plains = sideboard_card(&mut state, ALICE, "Plains");
    let theirs = sideboard_card(&mut state, BOB, "Mind Stone");

    activate_ability(&mut state, ALICE, karn, KARN_MINUS_TWO, vec![], &[]).unwrap();
    resolve(&mut state);

    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the wish choice");
    };
    for artifact in &artifacts {
        assert!(legal.contains(&object(*artifact)));
    }
    assert!(!legal.contains(&object(plains)));
    assert!(!legal.contains(&object(theirs)));
}

#[test]
fn eldrazi_temple_mana_pays_for_kozileks_command() {
    let mut state = game();
    let temple = permanent(&mut state, ALICE, "Eldrazi Temple");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let command = in_hand(&mut state, ALICE, "Kozilek's Command");
    activate_mana_ability(&mut state, ALICE, temple, 1).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: command,
            modes: Some(vec![0, 2]),
            targets: Some(vec![player(ALICE), object(bears)]),
            x: Some(2),
            ..Default::default()
        },
    )
    .unwrap();

    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::Colorless), 0);
    assert_eq!(state.stack.len(), 1);
}

// CR 702.131b: ascend on a permanent checks continuously for ten permanents.
#[test]
fn ocelot_pride_ascends_with_ten_permanents_and_copies_the_new_cat() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ocelot Pride");
    for _ in 0..9 {
        permanent(&mut state, ALICE, "Plains");
    }
    state.get_player_mut(ALICE).unwrap().life_total += 1;
    let gained = in_hand(&mut state, ALICE, "Healing Salve");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    cast(&mut state, ALICE, gained, vec![player(ALICE)]).unwrap();
    resolve(&mut state);
    check_state_and_triggers(&mut state);

    go_to_end_step(&mut state);
    while !state.stack.is_empty() {
        resolve(&mut state);
    }

    assert_eq!(tokens_named(&state, "Cat").len(), 2);
}
