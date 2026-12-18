use super::tests_support::{
    add_mana, answer, cast, definition, game, graveyard, hand, in_graveyard, in_hand, in_library,
    object, object_named, permanent, power_toughness, resolve, ALICE, BOB,
};
use crate::engine::actions::{
    activate_ability, activate_mana_ability, check_state_and_triggers, play_land,
};
use crate::game::ability::all_activated;
use crate::game::card::CardType;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaType, SymbolPayment};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const FIRST: u32 = 0;
const MANA_ABILITY: usize = 0;
const HASTE_ABILITY: usize = 1;
const COPY_SPELL_ABILITY: usize = 1;
const COPY_CREATURE_ABILITY: usize = 2;
const EARTHBEND_ABILITY: usize = 1;

pub(super) fn paid(symbols: &[&[ManaType]]) -> Vec<SymbolPayment> {
    symbols
        .iter()
        .map(|paid_with| SymbolPayment {
            paid_with: paid_with.to_vec(),
        })
        .collect()
}

/// Answers a choice of modes with the option labeled `label`, or a choice
/// of objects with the first object named `label`.
pub(super) fn choose_named(state: &mut GameState, player_id: &str, label: &str) {
    let kind = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone());
    let choice = match kind {
        Some(DecisionKind::ChooseMode { options, .. }) => {
            let index = options.iter().position(|option| option == label).unwrap();
            DecisionAnswer::Modes(vec![index as u32])
        }
        Some(DecisionKind::ChooseObjects { .. }) => {
            DecisionAnswer::Objects(vec![object_named(state, label)])
        }
        other => panic!("a choice of modes or objects is pending, got {other:?}"),
    };
    answer(state, player_id, choice);
}

fn choose_first(state: &mut GameState) {
    answer(state, ALICE, DecisionAnswer::Modes(vec![FIRST]));
}

#[test]
fn tolaria_west_enters_tapped_and_transmutes_for_a_land() {
    let mut state = game();
    let west = in_hand(&mut state, ALICE, "Tolaria West");
    let saga = in_library(&mut state, ALICE, &["Urza's Saga"])[0];
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    let blue = [ManaType::Blue];
    activate_ability(
        &mut state,
        ALICE,
        west,
        0,
        vec![],
        &paid(&[&blue, &blue, &blue]),
    )
    .unwrap();
    resolve(&mut state);
    choose_first(&mut state);

    assert!(graveyard(&state, ALICE).contains(&west));
    assert!(hand(&state, ALICE).contains(&saga));

    let second = in_hand(&mut state, ALICE, "Tolaria West");
    play_land(&mut state, ALICE, second).unwrap();
    assert!(state.objects[&second].tapped);
}

#[test]
fn crumbling_vestige_enters_tapped_and_adds_one_mana_of_any_color() {
    let mut state = game();
    let vestige = in_hand(&mut state, ALICE, "Crumbling Vestige");

    play_land(&mut state, ALICE, vestige).unwrap();
    resolve(&mut state);
    choose_first(&mut state);

    assert!(state.objects[&vestige].tapped);
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    assert_eq!(pool.available(ManaType::White), 1);
}

#[test]
fn a_bounce_land_returns_a_land_and_taps_for_two_colors() {
    for (name, colors) in [
        ("Simic Growth Chamber", [ManaType::Green, ManaType::Blue]),
        ("Gruul Turf", [ManaType::Red, ManaType::Green]),
    ] {
        let mut state = game();
        let forest = permanent(&mut state, ALICE, "Forest");
        let bounce = in_hand(&mut state, ALICE, name);

        play_land(&mut state, ALICE, bounce).unwrap();
        resolve(&mut state);
        choose_named(&mut state, ALICE, "Forest");

        assert!(hand(&state, ALICE).contains(&forest), "{name}");
        assert!(state.objects[&bounce].tapped, "{name}");
        state.objects.get_mut(&bounce).unwrap().tapped = false;
        activate_mana_ability(&mut state, ALICE, bounce, MANA_ABILITY).unwrap();
        let pool = &state.get_player(ALICE).unwrap().mana_pool;
        for color in colors {
            assert_eq!(pool.available(color), 1, "{name}");
        }
    }
}

#[test]
fn echoing_deeps_enters_tapped_as_a_copy_of_a_graveyard_land_and_is_a_cave() {
    let mut state = game();
    in_graveyard(&mut state, BOB, "Urza's Saga");
    let chamber = in_graveyard(&mut state, ALICE, "Boseiju, Who Endures");
    let deeps = in_hand(&mut state, ALICE, "Echoing Deeps");

    play_land(&mut state, ALICE, deeps).unwrap();
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("Echoing Deeps asks which land to copy");
    };
    let index = options
        .iter()
        .position(|option| option == "Boseiju, Who Endures")
        .unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index as u32]));

    let card = state.effective_card(deeps).unwrap();
    assert_eq!(
        state.objects[&deeps].definition.name,
        "Boseiju, Who Endures"
    );
    assert!(card.subtypes.contains(&"Cave".to_string()));
    assert!(state.objects[&deeps].tapped);
    assert!(graveyard(&state, ALICE).contains(&chamber));
    assert_eq!(state.lands_played_this_turn, 1);

    state.move_object(deeps, ZoneType::Graveyard);
    assert_eq!(state.objects[&deeps].definition.name, "Echoing Deeps");
}

#[test]
fn echoing_deeps_copying_nothing_enters_untapped() {
    let mut state = game();
    in_graveyard(&mut state, ALICE, "Forest");
    let deeps = in_hand(&mut state, ALICE, "Echoing Deeps");

    play_land(&mut state, ALICE, deeps).unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![]));

    assert_eq!(state.objects[&deeps].definition.name, "Echoing Deeps");
    assert!(!state.objects[&deeps].tapped);
}

#[test]
fn vesuva_copies_a_land_on_the_battlefield_and_gets_its_enters_trigger() {
    let mut state = game();
    let forest = permanent(&mut state, ALICE, "Forest");
    permanent(&mut state, ALICE, "Gruul Turf");
    let vesuva = in_hand(&mut state, ALICE, "Vesuva");

    play_land(&mut state, ALICE, vesuva).unwrap();
    let Some(DecisionKind::ChooseMode { options, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| decision.kind.clone())
    else {
        panic!("Vesuva asks which land to copy");
    };
    let index = options
        .iter()
        .position(|option| option == "Gruul Turf")
        .unwrap();
    answer(&mut state, ALICE, DecisionAnswer::Modes(vec![index as u32]));
    resolve(&mut state);
    choose_named(&mut state, ALICE, "Forest");

    assert_eq!(state.objects[&vesuva].definition.name, "Gruul Turf");
    assert!(state.objects[&vesuva].tapped);
    assert!(hand(&state, ALICE).contains(&forest));
}

#[test]
fn hanweir_battlements_taps_for_colorless_and_gives_haste() {
    let mut state = game();
    let battlements = permanent(&mut state, ALICE, "Hanweir Battlements");
    let titan = permanent(&mut state, ALICE, "Primeval Titan");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    activate_ability(
        &mut state,
        ALICE,
        battlements,
        HASTE_ABILITY,
        vec![object(titan)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.has_effective_keyword(titan, &Keyword::Haste));
    let abilities = all_activated(&definition("Hanweir Battlements"), ZoneType::Battlefield);
    assert!(abilities[MANA_ABILITY].is_mana_ability);
}

#[test]
fn mirrorpool_copies_an_instant_and_makes_a_token_copy_of_a_creature() {
    let mut state = game();
    let pool = permanent(&mut state, ALICE, "Mirrorpool");
    let pact = in_hand(&mut state, ALICE, "Summoner's Pact");
    cast(&mut state, ALICE, pact, vec![]).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 3);
    let colorless = [ManaType::Colorless];
    let two = [ManaType::Colorless, ManaType::Colorless];

    activate_ability(
        &mut state,
        ALICE,
        pool,
        COPY_SPELL_ABILITY,
        vec![object(pact)],
        &paid(&[&two, &colorless]),
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&pool));
    let pacts = state
        .stack
        .entries()
        .iter()
        .filter(|entry| {
            entry.source_id() == pact
                || state
                    .objects
                    .get(&entry.source_id())
                    .is_some_and(|card| card.is_copy)
        })
        .count();
    assert_eq!(pacts, 2, "the copy waits above Summoner's Pact");

    let mut state = game();
    let pool = permanent(&mut state, ALICE, "Mirrorpool");
    let titan = permanent(&mut state, ALICE, "Primeval Titan");
    add_mana(&mut state, ALICE, ManaType::Colorless, 5);
    let four = [ManaType::Colorless; 4];
    activate_ability(
        &mut state,
        ALICE,
        pool,
        COPY_CREATURE_ABILITY,
        vec![object(titan)],
        &paid(&[&four, &colorless]),
    )
    .unwrap();
    resolve(&mut state);
    let titans = state
        .battlefield
        .iter()
        .filter(|id| state.objects[*id].definition.name == "Primeval Titan")
        .count();
    assert_eq!(titans, 2);
}

#[test]
fn boseiju_channel_destroys_an_opponents_nonbasic_land_and_they_may_fetch_a_basic_type() {
    let mut state = game();
    let boseiju = in_hand(&mut state, ALICE, "Boseiju, Who Endures");
    let saga = permanent(&mut state, BOB, "Urza's Saga");
    let forest = in_library(&mut state, BOB, &["Forest"])[0];
    add_mana(&mut state, ALICE, ManaType::Green, 2);

    let green = [ManaType::Green];
    activate_ability(
        &mut state,
        ALICE,
        boseiju,
        0,
        vec![object(saga)],
        &paid(&[&green, &green]),
    )
    .unwrap();
    resolve(&mut state);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![FIRST]));

    assert!(graveyard(&state, BOB).contains(&saga));
    assert!(state.battlefield.contains(&forest));
    assert!(graveyard(&state, ALICE).contains(&boseiju));
}

#[test]
fn dryad_arbor_is_a_green_land_creature_that_taps_for_green() {
    let mut state = game();
    let arbor = in_hand(&mut state, ALICE, "Dryad Arbor");

    play_land(&mut state, ALICE, arbor).unwrap();

    let card = state.effective_card(arbor).unwrap();
    assert!(card.card_types.contains(&CardType::Land));
    assert!(card.is_creature());
    assert_eq!(power_toughness(&state, arbor), (1, 1));
    assert!(activate_mana_ability(&mut state, ALICE, arbor, MANA_ABILITY).is_err());
}

#[test]
fn yavimaya_makes_every_land_a_forest_that_taps_for_green() {
    let mut state = game();
    permanent(&mut state, ALICE, "Yavimaya, Cradle of Growth");
    let vestige = permanent(&mut state, BOB, "Crumbling Vestige");

    let card = state.effective_card(vestige).unwrap();
    assert!(card.subtypes.contains(&"Forest".to_string()));
    let green = card
        .activated_abilities(ZoneType::Battlefield)
        .iter()
        .filter(|ability| ability.is_mana_ability)
        .count();
    assert_eq!(green, 2);
}

#[test]
fn roiling_canopy_pumps_a_creature_when_a_sixth_forest_enters() {
    let mut state = game();
    permanent(&mut state, ALICE, "Roiling Canopy");
    for _ in 0..4 {
        permanent(&mut state, ALICE, "Forest");
    }
    permanent(&mut state, ALICE, "Arboreal Grazer");
    let forest = in_hand(&mut state, ALICE, "Forest");

    play_land(&mut state, ALICE, forest).unwrap();
    assert!(
        state.stack.is_empty(),
        "five Forests with the new one is too few"
    );

    let mut state = game();
    permanent(&mut state, ALICE, "Roiling Canopy");
    for _ in 0..5 {
        permanent(&mut state, ALICE, "Forest");
    }
    let grazer_two = permanent(&mut state, ALICE, "Arboreal Grazer");
    let forest = in_hand(&mut state, ALICE, "Forest");
    play_land(&mut state, ALICE, forest).unwrap();
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(grazer_two)]),
        );
    }
    resolve(&mut state);

    assert_eq!(power_toughness(&state, grazer_two), (3, 6));
}

#[test]
fn skyline_cascade_keeps_an_opposing_creature_tapped_through_its_next_untap() {
    let mut state = game();
    let titan = permanent(&mut state, BOB, "Primeval Titan");
    state.objects.get_mut(&titan).unwrap().tapped = true;
    let cascade = in_hand(&mut state, ALICE, "Skyline Cascade");

    play_land(&mut state, ALICE, cascade).unwrap();
    if state.pending_decision.is_some() {
        answer(
            &mut state,
            ALICE,
            DecisionAnswer::Objects(vec![object(titan)]),
        );
    }
    resolve(&mut state);

    assert!(state.objects[&cascade].tapped);
    let untapped_now: Vec<_> = state.take_exerted(BOB).into_iter().collect();
    assert_eq!(untapped_now, vec![titan]);
}

#[test]
fn ba_sing_se_enters_untapped_with_a_basic_and_earthbends_a_land() {
    let mut state = game();
    let forest = permanent(&mut state, ALICE, "Forest");
    let ba_sing_se = in_hand(&mut state, ALICE, "Ba Sing Se");
    play_land(&mut state, ALICE, ba_sing_se).unwrap();
    assert!(!state.objects[&ba_sing_se].tapped);

    add_mana(&mut state, ALICE, ManaType::Green, 3);
    let green = [ManaType::Green];
    let two = [ManaType::Green, ManaType::Green];
    activate_ability(
        &mut state,
        ALICE,
        ba_sing_se,
        EARTHBEND_ABILITY,
        vec![object(forest)],
        &paid(&[&two, &green]),
    )
    .unwrap();
    resolve(&mut state);

    let card = state.effective_card(forest).unwrap();
    assert!(card.is_creature());
    assert!(card.has_keyword(&Keyword::Haste));
    assert_eq!(power_toughness(&state, forest), (2, 2));

    state.move_object(forest, ZoneType::Graveyard);
    check_state_and_triggers(&mut state);
    resolve(&mut state);
    assert!(state.battlefield.contains(&forest));
    assert!(state.objects[&forest].tapped);
    assert!(!state.effective_card(forest).unwrap().is_creature());
}

#[test]
fn ba_sing_se_enters_tapped_without_a_basic_land() {
    let mut state = game();
    let ba_sing_se = in_hand(&mut state, ALICE, "Ba Sing Se");

    play_land(&mut state, ALICE, ba_sing_se).unwrap();

    assert!(state.objects[&ba_sing_se].tapped);
}
