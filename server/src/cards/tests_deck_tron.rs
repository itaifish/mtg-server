use super::card_by_name;
use super::tests_support::{
    add_mana, answer, definition, game, in_hand, in_library, life, object, permanent, player,
    power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::combat::declare_attackers;
use crate::engine::actions::{
    activate_ability, activate_mana_ability, cast_spell_with, pass_priority,
};
use crate::engine::triggers::process_pending_triggers;
use crate::game::card::{CardType, ObjectId};
use crate::game::counter::CounterType;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::phases_and_steps::{BeginningStep, CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const DECK_B: [&str; 31] = [
    "All Is Dust",
    "Chalice of the Void",
    "Trinisphere",
    "Dismember",
    "Expedition Map",
    "Ugin, Eye of the Storms",
    "Karn, the Great Creator",
    "Kozilek's Command",
    "Mind Stone",
    "Ulamog, the Ceaseless Hunger",
    "Glaring Fleshraker",
    "Devourer of Destiny",
    "Thought-Knot Seer",
    "Swamp",
    "Wastes",
    "Ugin's Labyrinth",
    "Urza's Mine",
    "Urza's Power Plant",
    "Eldrazi Temple",
    "Urza's Tower",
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
];

fn payment(mana: ManaType, amount: u32) -> Vec<SymbolPayment> {
    vec![SymbolPayment {
        paid_with: vec![mana; amount as usize],
    }]
}

fn no_payment() -> Vec<SymbolPayment> {
    vec![]
}

fn sideboard_card(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let cards = in_library(state, owner, &[name]);
    let id = cards[0];
    let zones = state.player_zones.get_mut(owner).unwrap();
    zones.library.retain(|card| *card != id);
    zones.sideboard.insert(id);
    id
}

fn named_counter(state: &GameState, object_id: ObjectId, prefix: &str) -> Option<String> {
    state.objects[&object_id]
        .counters
        .iter()
        .find_map(|entry| match &entry.counter_type {
            CounterType::Named(name) if name.starts_with(prefix) => Some(name.clone()),
            _ => None,
        })
}

fn mode_index(state: &GameState, label: &str) -> u32 {
    match &state.pending_decision.as_ref().unwrap().kind {
        DecisionKind::ChooseMode { options, .. } => options
            .iter()
            .position(|option| option == label)
            .unwrap_or_else(|| panic!("{label} is not one of {options:?}"))
            as u32,
        other => panic!("expected a mode choice, got {other:?}"),
    }
}

#[test]
fn every_deck_b_card_name_is_registered() {
    for name in DECK_B {
        assert!(card_by_name(name).is_some(), "{name} is not registered");
    }
}

#[test]
fn expedition_map_searches_a_land_into_hand() {
    let mut state = game();
    let map = permanent(&mut state, ALICE, "Expedition Map");
    let forest = in_library(&mut state, ALICE, &["Forest"])[0];
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    activate_ability(
        &mut state,
        ALICE,
        map,
        0,
        vec![],
        &payment(ManaType::Colorless, 2),
    )
    .unwrap();
    resolve(&mut state);
    let index = mode_index(&state, "Forest");
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    assert!(state.player_zones[ALICE].hand.contains(&forest));
    assert!(state.player_zones[ALICE].graveyard.contains(&map));
}

#[test]
fn mind_stone_makes_mana_and_draws_for_its_sacrifice_ability() {
    let mut state = game();
    let stone = permanent(&mut state, ALICE, "Mind Stone");
    let card = in_library(&mut state, ALICE, &["Forest"])[0];

    activate_mana_ability(&mut state, ALICE, stone, 0).unwrap();
    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Colorless),
        1
    );

    state.objects.get_mut(&stone).unwrap().tapped = false;
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);
    activate_ability(
        &mut state,
        ALICE,
        stone,
        1,
        vec![],
        &payment(ManaType::Colorless, 1),
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.player_zones[ALICE].hand.contains(&card));
    assert!(state.player_zones[ALICE].graveyard.contains(&stone));
}

#[test]
fn karn_stops_opponents_artifacts_and_animates_one_until_his_next_turn() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let stone = permanent(&mut state, BOB, "Mind Stone");
    add_mana(&mut state, ALICE, ManaType::Colorless, 1);

    pass_priority(&mut state, ALICE).unwrap();
    let result = activate_mana_ability(&mut state, BOB, stone, 0);
    assert!(result.is_err(), "Karn must stop the mana ability");

    pass_priority(&mut state, BOB).unwrap();
    state.phase = Phase::PrecombatMain;
    state.priority_index = state
        .living_turn_order
        .iter()
        .position(|player_id| player_id == ALICE)
        .unwrap();
    state.players_passed.clear();
    activate_ability(
        &mut state,
        ALICE,
        karn,
        0,
        vec![object(stone)],
        &no_payment(),
    )
    .unwrap();
    resolve(&mut state);

    let animated = state.effective_card(stone).unwrap();
    assert!(animated.card_types.contains(&CardType::Creature));
    assert_eq!(animated.power, Some(2));
    assert_eq!(animated.toughness, Some(2));

    state.advance_turn();
    assert!(state
        .effective_card(stone)
        .unwrap()
        .card_types
        .contains(&CardType::Creature));
    state.advance_turn();
    assert!(!state
        .effective_card(stone)
        .unwrap()
        .card_types
        .contains(&CardType::Creature));
}

#[test]
fn karn_minus_two_brings_a_sideboard_artifact_to_hand() {
    let mut state = game();
    let karn = permanent(&mut state, ALICE, "Karn, the Great Creator");
    let stone = sideboard_card(&mut state, ALICE, "Mind Stone");

    activate_ability(&mut state, ALICE, karn, 1, vec![], &no_payment()).unwrap();
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(stone)]),
    );

    assert!(state.player_zones[ALICE].hand.contains(&stone));
    assert!(!state.player_zones[ALICE].sideboard.contains(&stone));
    assert_eq!(state.objects[&karn].loyalty_counters, 3);
}

#[test]
fn ugin_plus_two_gains_life_and_draws() {
    let mut state = game();
    let ugin = permanent(&mut state, ALICE, "Ugin, Eye of the Storms");
    let card = in_library(&mut state, ALICE, &["Forest"])[0];
    let starting_life = life(&state, ALICE);

    activate_ability(&mut state, ALICE, ugin, 0, vec![], &no_payment()).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), starting_life + 3);
    assert!(state.player_zones[ALICE].hand.contains(&card));
}

#[test]
fn ugin_zero_adds_three_colorless_mana_through_the_stack() {
    let mut state = game();
    let ugin = permanent(&mut state, ALICE, "Ugin, Eye of the Storms");

    activate_ability(&mut state, ALICE, ugin, 1, vec![], &no_payment()).unwrap();
    assert!(
        !state.stack.is_empty(),
        "the loyalty ability uses the stack"
    );
    resolve(&mut state);

    assert_eq!(
        state
            .get_player(ALICE)
            .unwrap()
            .mana_pool
            .available(ManaType::Colorless),
        3
    );
}

#[test]
fn ugin_minus_eleven_exiles_a_colorless_nonland_that_can_be_cast_free() {
    let mut state = game();
    let ugin = permanent(&mut state, ALICE, "Ugin, Eye of the Storms");
    state.objects.get_mut(&ugin).unwrap().loyalty_counters = 11;
    let seer = in_library(&mut state, ALICE, &["Forest", "Thought-Knot Seer"])[1];

    activate_ability(&mut state, ALICE, ugin, 2, vec![], &no_payment()).unwrap();
    resolve(&mut state);
    let index = mode_index(&state, "Thought-Knot Seer");
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    assert!(state.exile.contains(&seer));
    assert!(state.may_cast_free_from_exile(ALICE, seer));
}

#[test]
fn walking_ballista_enters_with_counters_and_pings_by_removing_one() {
    let mut state = game();
    let ballista = in_hand(&mut state, ALICE, "Walking Ballista");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        crate::game::casting::CastRequest {
            object_id: ballista,
            payment: Some(vec![
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
                SymbolPayment {
                    paid_with: vec![ManaType::Colorless],
                },
            ]),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(power_toughness(&state, ballista), (1, 1));

    add_mana(&mut state, ALICE, ManaType::Colorless, 4);
    activate_ability(
        &mut state,
        ALICE,
        ballista,
        0,
        vec![],
        &payment(ManaType::Colorless, 4),
    )
    .unwrap();
    resolve(&mut state);
    assert_eq!(power_toughness(&state, ballista), (2, 2));

    activate_ability(
        &mut state,
        ALICE,
        ballista,
        1,
        vec![player(BOB)],
        &no_payment(),
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 19);
    assert_eq!(power_toughness(&state, ballista), (1, 1));
}

#[test]
fn disruptor_flute_names_a_card_and_taxes_only_its_nonmana_abilities() {
    let mut state = game();
    let flute = in_hand(&mut state, ALICE, "Disruptor Flute");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        crate::game::casting::CastRequest {
            object_id: flute,
            payment: Some(payment(ManaType::Colorless, 2)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    resolve(&mut state);
    let index = mode_index(&state, "Mind Stone");
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index]));

    assert_eq!(
        named_counter(&state, flute, "card-name:").as_deref(),
        Some("card-name:Mind Stone")
    );
    let stone = permanent(&mut state, BOB, "Mind Stone");
    add_mana(&mut state, BOB, ManaType::Colorless, 1);
    pass_priority(&mut state, ALICE).unwrap();
    activate_mana_ability(&mut state, BOB, stone, 0).unwrap();
    let blocked = activate_ability(
        &mut state,
        BOB,
        stone,
        1,
        vec![],
        &payment(ManaType::Colorless, 1),
    );
    assert!(blocked.is_err());
    assert_eq!(
        state
            .spell_cost_changes_for_card(BOB, &definition("Mind Stone"))
            .increase,
        3
    );
}

#[test]
fn filigree_sylex_adds_oil_and_sweeps_the_matching_mana_value() {
    let mut state = game();
    let sylex = permanent(&mut state, ALICE, "The Filigree Sylex");
    let mind_stone = permanent(&mut state, BOB, "Mind Stone");
    let map = permanent(&mut state, BOB, "Expedition Map");
    state
        .objects
        .get_mut(&sylex)
        .unwrap()
        .add_counters(CounterType::Named("oil".into()), 2);

    activate_ability(&mut state, ALICE, sylex, 1, vec![], &no_payment()).unwrap();
    resolve(&mut state);

    assert!(state.player_zones[BOB].graveyard.contains(&mind_stone));
    assert!(state.battlefield.contains(&map));
    assert!(state.player_zones[ALICE].graveyard.contains(&sylex));
}

#[test]
fn filigree_sylex_removes_ten_oil_counters_to_deal_ten_damage() {
    let mut state = game();
    let sylex = permanent(&mut state, ALICE, "The Filigree Sylex");
    state
        .objects
        .get_mut(&sylex)
        .unwrap()
        .add_counters(CounterType::Named("oil".into()), 10);

    activate_ability(
        &mut state,
        ALICE,
        sylex,
        2,
        vec![player(BOB)],
        &no_payment(),
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 10);
    assert!(state.player_zones[ALICE].graveyard.contains(&sylex));
}

#[test]
fn extinguisher_battleship_stations_and_becomes_a_creature_at_five_charge() {
    let mut state = game();
    let ship = permanent(&mut state, ALICE, "Extinguisher Battleship");
    let bear = permanent(&mut state, ALICE, "Grizzly Bears");

    activate_ability(&mut state, ALICE, ship, 0, vec![], &no_payment()).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![0]));
    resolve(&mut state);

    assert_eq!(
        state.objects[&ship].counter_count(&CounterType::Named("charge".into())),
        2
    );
    assert!(state.objects[&bear].tapped);

    state
        .objects
        .get_mut(&ship)
        .unwrap()
        .add_counters(CounterType::Named("charge".into()), 3);
    let effective = state.effective_card(ship).unwrap();
    assert!(effective.is_creature());
    assert!(effective.has_keyword(&crate::game::keyword::Keyword::Flying));
    assert!(effective.has_keyword(&crate::game::keyword::Keyword::Trample));
}

#[test]
fn extinguisher_battleship_etb_destroys_then_damages_each_creature() {
    let mut state = game();
    let ship = in_hand(&mut state, ALICE, "Extinguisher Battleship");
    let stone = permanent(&mut state, BOB, "Mind Stone");
    let bear = permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Colorless, 8);

    cast_spell_with(
        &mut state,
        ALICE,
        crate::game::casting::CastRequest {
            object_id: ship,
            payment: Some(payment(ManaType::Colorless, 8)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(stone)]),
        );
    }
    resolve(&mut state);

    assert!(state.player_zones[BOB].graveyard.contains(&stone));
    assert!(state.player_zones[BOB].graveyard.contains(&bear));
}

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

    crate::engine::actions::etb::put_on_battlefield(&mut state, bear, false);
    assert!(state.player_zones[ALICE].graveyard.contains(&bear));
    assert_eq!(
        state.cast_prohibition(ALICE, ZoneType::Graveyard),
        Some(crate::game::continuous::CANT_CAST_FROM_ZONE)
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
        crate::game::casting::CastRequest {
            object_id: titan,
            payment: Some(payment(ManaType::Colorless, 8)),
            targets: Some(vec![]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);
    resolve(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![
            object(plains),
            object(island),
            object(swamp),
            object(mountain),
            object(forest),
        ]),
    );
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
    crate::engine::actions::pregame::reveal_opening_hand_card(&mut state, ALICE, devourer).unwrap();
    state.phase = Phase::Beginning(BeginningStep::Untap);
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
        crate::game::casting::CastRequest {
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
        crate::game::casting::CastRequest {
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
