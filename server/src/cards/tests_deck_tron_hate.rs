use super::tests_deck_tron::{mode_index, no_payment, payment};
use super::tests_support::{
    add_mana, answer, game, in_hand, in_library, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::etb::put_on_battlefield;
use crate::engine::actions::pregame::reveal_opening_hand_card;
use crate::engine::actions::{activate_ability, activate_mana_ability, cast_spell_with};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::CardType;
use crate::game::casting::CastRequest;
use crate::game::continuous::CANT_CAST_FROM_ZONE;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer};
use crate::game::zone::ZoneType;

#[test]
fn grafdiggers_cage_stops_graveyard_and_library_entries_and_casts() {
    let mut state = game();
    permanent(&mut state, ALICE, "Grafdigger's Cage");
    let bear = in_library(&mut state, ALICE, &["Grizzly Bears"])[0];
    state.player_zones.get_mut(ALICE).unwrap().library.clear();
    state
        .player_zones
        .get_mut(ALICE)
        .unwrap()
        .graveyard
        .push(bear);

    put_on_battlefield(&mut state, bear, false);
    assert!(state.player_zones[ALICE].graveyard.contains(&bear));
    assert_eq!(
        state.cast_prohibition(ALICE, ZoneType::Graveyard),
        Some(CANT_CAST_FROM_ZONE)
    );
}

#[test]
fn sundering_titan_destroys_one_land_of_each_basic_type() {
    let mut state = game();
    let titan = in_hand(&mut state, ALICE, "Sundering Titan");
    let plains = permanent(&mut state, BOB, "Plains");
    let island = permanent(&mut state, BOB, "Island");
    let swamp = permanent(&mut state, BOB, "Swamp");
    let mountain = permanent(&mut state, BOB, "Mountain");
    let forest = permanent(&mut state, BOB, "Forest");
    add_mana(&mut state, ALICE, ManaType::Colorless, 8);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: titan,
            payment: Some(payment(ManaType::Colorless, 8)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    resolve(&mut state);
    // One question per basic land type, in the order Plains, Island,
    // Swamp, Mountain, Forest.
    for land in [plains, island, swamp, mountain, forest] {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(land)]),
        );
    }
    resolve(&mut state);

    for land in [plains, island, swamp, mountain, forest] {
        assert!(state.player_zones[BOB].graveyard.contains(&land));
    }
}

#[test]
fn liquimetal_coating_adds_artifact_to_a_permanent() {
    let mut state = game();
    let coating = permanent(&mut state, ALICE, "Liquimetal Coating");
    let bear = permanent(&mut state, BOB, "Grizzly Bears");

    activate_ability(
        &mut state,
        ALICE,
        coating,
        0,
        vec![object(bear)],
        &no_payment(),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state
        .effective_card(bear)
        .unwrap()
        .card_types
        .contains(&CardType::Artifact));
}

#[test]
fn ensnaring_bridge_blocks_attackers_with_more_power_than_the_hand() {
    let mut state = game();
    permanent(&mut state, ALICE, "Ensnaring Bridge");
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    in_hand(&mut state, ALICE, "Forest");
    state.active_player_index = state
        .living_turn_order
        .iter()
        .position(|player_id| player_id == BOB)
        .unwrap();
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    state.priority_index = state.active_player_index;

    let attackers = vec![AttackerInfo {
        object_id: bear,
        target: AttackTarget::Player(ALICE.into()),
    }];
    assert!(declare_attackers(&mut state, BOB, attackers.clone()).is_err());

    in_hand(&mut state, ALICE, "Forest");
    declare_attackers(&mut state, BOB, attackers).unwrap();
}

#[test]
fn stone_brain_exiles_named_cards_and_replaces_hand_cards() {
    let mut state = game();
    let brain = permanent(&mut state, ALICE, "The Stone Brain");
    let hand_bolts = [
        in_hand(&mut state, BOB, "Lightning Bolt"),
        in_hand(&mut state, BOB, "Lightning Bolt"),
    ];
    in_hand(&mut state, BOB, "Forest");
    let graveyard_bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .hand
        .remove(&graveyard_bolt);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .graveyard
        .push(graveyard_bolt);
    let library_bolt = in_library(&mut state, BOB, &["Lightning Bolt"])[0];
    in_library(&mut state, BOB, &["Forest", "Forest", "Forest"]);
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    activate_ability(
        &mut state,
        ALICE,
        brain,
        0,
        vec![player(BOB)],
        &payment(ManaType::Colorless, 2),
    )
    .unwrap();
    resolve(&mut state);
    let index = mode_index(&state, "Lightning Bolt");
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    for card in [hand_bolts[0], hand_bolts[1], graveyard_bolt, library_bolt] {
        assert!(state.exile.contains(&card));
    }
    assert!(state.exile.contains(&brain));
    // Two cards left the hand, so two were drawn.
    assert_eq!(state.player_zones[BOB].hand.len(), 3);
}

#[test]
fn tormods_crypt_exiles_a_players_graveyard() {
    let mut state = game();
    let crypt = permanent(&mut state, ALICE, "Tormod's Crypt");
    let first = in_hand(&mut state, BOB, "Lightning Bolt");
    let second = in_hand(&mut state, BOB, "Forest");
    for card in [first, second] {
        state.player_zones.get_mut(BOB).unwrap().hand.remove(&card);
        state
            .player_zones
            .get_mut(BOB)
            .unwrap()
            .graveyard
            .push(card);
    }

    activate_ability(
        &mut state,
        ALICE,
        crypt,
        0,
        vec![player(BOB)],
        &no_payment(),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.player_zones[BOB].graveyard.is_empty());
    assert!(state.exile.contains(&first) && state.exile.contains(&second));
}

#[test]
fn devourer_of_destiny_reveals_and_exiles_the_other_three_cards() {
    let mut state = game();
    let devourer = in_hand(&mut state, ALICE, "Devourer of Destiny");
    let library = in_library(
        &mut state,
        ALICE,
        &["Forest", "Mountain", "Swamp", "Plains", "Island"],
    );
    let pregame = &mut state.get_player_mut(ALICE).unwrap().pregame;
    pregame.opening_hand.insert(devourer);
    state.phase = Phase::Beginning(BeginningStep::Untap);
    reveal_opening_hand_card(&mut state, ALICE, devourer).unwrap();
    state.advance_phase();
    process_pending_triggers(&mut state);
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(library[3])]),
    );

    assert!(state.player_zones[ALICE].library.contains(&library[3]));
    assert!(state.player_zones[ALICE].library.contains(&library[0]));
    for card in &library[1..] {
        if *card != library[3] {
            assert!(state.exile.contains(card));
        }
    }
}

#[test]
fn urza_lands_add_bonus_mana_when_all_three_types_are_present() {
    let mut state = game();
    let mine = permanent(&mut state, ALICE, "Urza's Mine");
    let plant = permanent(&mut state, ALICE, "Urza's Power Plant");
    let tower = permanent(&mut state, ALICE, "Urza's Tower");
    assert_eq!(
        state.effective_card(mine).unwrap().subtypes,
        vec!["Urza's".to_string(), "Mine".to_string()]
    );

    activate_mana_ability(&mut state, ALICE, mine, 0).unwrap();
    activate_mana_ability(&mut state, ALICE, plant, 0).unwrap();
    activate_mana_ability(&mut state, ALICE, tower, 0).unwrap();

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Colorless),
        7
    );
}

#[test]
fn ugin_cast_trigger_exiles_a_colored_permanent() {
    let mut state = game();
    let ugin = in_hand(&mut state, ALICE, "Ugin, Eye of the Storms");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Colorless, 7);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ugin,
            payment: Some(payment(ManaType::Colorless, 7)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    process_pending_triggers(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bears)]),
    );
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.exile.contains(&bears));
    assert!(state.battlefield.contains(&ugin));
}

#[test]
fn ugin_cast_trigger_can_choose_no_target() {
    let mut state = game();
    let ugin = in_hand(&mut state, ALICE, "Ugin, Eye of the Storms");
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Colorless, 7);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: ugin,
            payment: Some(payment(ManaType::Colorless, 7)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    process_pending_triggers(&mut state);
    answer(&mut state, ALICE, DecisionAnswer::Objects(vec![]));
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.battlefield.contains(&bears));
    assert!(state.battlefield.contains(&ugin));
}
