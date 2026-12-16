use super::tests_support::{
    add_mana, answer, attack_bob, cast, game, graveyard, hand, in_graveyard, in_hand, in_library,
    life, object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::counter::CounterType;
use crate::game::event::TriggerEvent;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const DELVE_TWO: CastWay = CastWay::Alternative(2);
const FROG_FLYING_ABILITY: usize = 1;

fn bob_casts(state: &mut GameState) {
    state.active_player_index = 1;
    state.priority_index = 1;
}

fn alice_has_priority(state: &mut GameState) {
    state.priority_index = 0;
}

fn choose_option(state: &mut GameState, player_id: &str, label: &str) {
    let DecisionKind::ChooseMode { options, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected a mode choice");
    };
    let index = options
        .iter()
        .position(|option| option == label)
        .unwrap_or_else(|| panic!("{label} is not one of {options:?}")) as u32;
    answer(state, player_id, DecisionAnswer::Modes(vec![index]));
}

#[test]
fn murktide_regent_delves_and_enters_with_counters() {
    let mut state = game();
    let murktide = in_hand(&mut state, ALICE, "Murktide Regent");
    let counterspell = in_graveyard(&mut state, ALICE, "Counterspell");
    let thoughtseize = in_graveyard(&mut state, ALICE, "Thoughtseize");
    add_mana(&mut state, ALICE, ManaType::Blue, 5);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: murktide,
            targets: Some(vec![]),
            way: Some(DELVE_TWO),
            cost_objects: Some(vec![counterspell, thoughtseize]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.battlefield.contains(&murktide));
    assert!(state.exile.contains(&counterspell));
    assert!(state.exile.contains(&thoughtseize));
    assert_eq!(
        state.objects[&murktide].counter_count(&CounterType::plus_one_plus_one()),
        2
    );
}

#[test]
fn murktide_regent_grows_when_an_instant_leaves_the_graveyard() {
    let mut state = game();
    let murktide = permanent(&mut state, ALICE, "Murktide Regent");
    let counterspell = in_graveyard(&mut state, ALICE, "Counterspell");
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    in_library(&mut state, ALICE, &["Island"]);

    cast(&mut state, ALICE, cling, vec![object(counterspell)]).unwrap();
    resolve(&mut state);
    crate::engine::triggers::process_pending_triggers(&mut state);
    resolve(&mut state);

    assert_eq!(
        state.objects[&murktide].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
}

#[test]
fn orcish_bowmasters_pings_and_amasses_on_entry() {
    let mut state = game();
    let bowmasters = in_hand(&mut state, ALICE, "Orcish Bowmasters");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast(&mut state, ALICE, bowmasters, vec![]).unwrap();
    resolve(&mut state);
    let DecisionKind::ChooseObjects { .. } = &state.pending_decision.as_ref().unwrap().kind else {
        panic!("expected the Bowmasters target choice");
    };
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    resolve(&mut state);

    assert_eq!(life(&state, BOB), 19);
    assert!(state.battlefield.contains(&bowmasters));
    let armies = super::tests_support::tokens_named(&state, "Orc Army");
    assert_eq!(armies.len(), 1);
    assert_eq!(
        state.objects[&armies[0]].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
}

#[test]
fn orcish_bowmasters_triggers_when_an_opponent_draws_outside_the_draw_step() {
    let mut state = game();
    let bowmasters = permanent(&mut state, ALICE, "Orcish Bowmasters");
    in_library(&mut state, BOB, &["Island"]);
    let before = life(&state, BOB);

    state.draw_cards(BOB, 1);
    crate::engine::triggers::process_pending_triggers(&mut state);
    let DecisionKind::ChooseObjects { .. } = &state.pending_decision.as_ref().unwrap().kind else {
        panic!("expected the Bowmasters target choice");
    };
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![player(BOB)]),
    );
    resolve(&mut state);
    crate::engine::triggers::process_pending_triggers(&mut state);
    resolve(&mut state);

    assert_eq!(life(&state, BOB), before - 1);
    assert!(state.battlefield.contains(&bowmasters));
}

#[test]
fn psychic_frog_discards_for_a_counter() {
    let mut state = game();
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let island = in_hand(&mut state, ALICE, "Island");

    activate_ability(&mut state, ALICE, frog, 0, vec![], &[]).unwrap();
    choose_option(&mut state, ALICE, "Island");
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&island));
    assert_eq!(
        state.objects[&frog].counter_count(&CounterType::plus_one_plus_one()),
        1
    );
}

#[test]
fn psychic_frog_exiles_three_cards_for_flying() {
    let mut state = game();
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let exiled: Vec<_> = ["Island", "Swamp", "Counterspell"]
        .into_iter()
        .map(|name| in_graveyard(&mut state, ALICE, name))
        .collect();

    activate_ability(&mut state, ALICE, frog, FROG_FLYING_ABILITY, vec![], &[]).unwrap();
    for name in ["Island", "Swamp", "Counterspell"] {
        choose_option(&mut state, ALICE, name);
    }
    resolve(&mut state);
    for id in exiled {
        assert!(state.exile.contains(&id));
    }

    assert!(state
        .effective_card(frog)
        .unwrap()
        .has_keyword(&Keyword::Flying));
}

#[test]
fn subtlety_puts_a_creature_spell_on_the_bottom_of_its_owners_library() {
    let mut state = game();
    let frog = in_hand(&mut state, BOB, "Psychic Frog");
    let subtlety = in_hand(&mut state, ALICE, "Subtlety");
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Black, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 4);
    bob_casts(&mut state);
    cast(&mut state, BOB, frog, vec![]).unwrap();
    alice_has_priority(&mut state);
    cast(&mut state, ALICE, subtlety, vec![]).unwrap();
    resolve(&mut state);

    let DecisionKind::ChooseObjects { legal, .. } = &state.pending_decision.as_ref().unwrap().kind
    else {
        panic!("expected the choice of Subtlety's target");
    };
    assert_eq!(legal, &vec![object(frog)]);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(frog)]),
    );
    resolve(&mut state);
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    answer(&mut state, BOB, DecisionAnswer::Modes(vec![1]));

    assert_eq!(state.player_zones[BOB].library[0], frog);
}

#[test]
fn tamiyo_transforms_on_the_third_card_drawn_in_a_turn() {
    let mut state = game();
    let tamiyo = permanent(&mut state, ALICE, "Tamiyo, Inquisitive Student");
    in_library(&mut state, ALICE, &["Island", "Island", "Island"]);

    state.draw_cards(ALICE, 3);
    resolve(&mut state);
    resolve(&mut state);

    assert!(state.objects[&tamiyo].transformed);
    assert_eq!(
        state.objects[&tamiyo].definition.name,
        "Tamiyo, Seasoned Scholar"
    );
}

#[test]
fn tamiyo_investigates_when_she_attacks() {
    let mut state = game();
    let tamiyo = permanent(&mut state, ALICE, "Tamiyo, Inquisitive Student");

    attack_bob(&mut state, &[tamiyo]);
    resolve(&mut state);

    assert_eq!(super::tests_support::tokens_named(&state, "Clue").len(), 1);
}

#[test]
fn harbinger_of_the_seas_turns_nonbasic_lands_into_islands() {
    let mut state = game();
    let grave = permanent(&mut state, BOB, "Watery Grave");
    let forest = permanent(&mut state, ALICE, "Forest");
    let harbinger = in_hand(&mut state, ALICE, "Harbinger of the Seas");
    add_mana(&mut state, ALICE, ManaType::Blue, 3);

    cast(&mut state, ALICE, harbinger, vec![]).unwrap();
    resolve(&mut state);

    let grave_types = state.effective_card(grave).unwrap();
    assert!(grave_types.subtypes.contains(&"Island".to_string()));
    assert!(!grave_types.subtypes.contains(&"Swamp".to_string()));
    let basic_forest = state.effective_card(forest).unwrap();
    assert!(basic_forest.subtypes.contains(&"Forest".to_string()));
}

#[test]
fn the_new_creatures_have_their_printed_keywords() {
    let flash = super::card_by_name("Orcish Bowmasters").unwrap();
    assert!(flash.keywords.contains_key(&Keyword::Flash));
    let frog = super::card_by_name("Psychic Frog").unwrap();
    assert_eq!(frog.power, Some(1));
    assert_eq!(frog.toughness, Some(2));
    let tamiyo = super::card_by_name("Tamiyo, Inquisitive Student").unwrap();
    assert!(tamiyo.back_face.is_some());
    let back = tamiyo.back_face.as_ref().unwrap();
    assert_eq!(back.loyalty, Some(3));
    let regent = super::card_by_name("Murktide Regent").unwrap();
    assert_eq!(
        regent
            .casting
            .alternative_costs
            .iter()
            .filter(|cost| cost.kind == crate::game::casting::AlternativeCostKind::Delve)
            .count(),
        6
    );
}

#[test]
fn tamiyo_back_face_has_loyalty_abilities() {
    let tamiyo = super::card_by_name("Tamiyo, Inquisitive Student").unwrap();
    let back = tamiyo.back_face.as_ref().unwrap();
    assert_eq!(
        back.abilities
            .activated_in(crate::game::zone::ZoneType::Battlefield)
            .len(),
        3
    );
}

#[test]
fn tamiyo_seasoned_scholar_returns_an_instant_from_the_graveyard() {
    let mut state = game();
    let tamiyo_def = super::card_by_name("Tamiyo, Inquisitive Student")
        .unwrap()
        .back_face
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let tamiyo = super::tests_support::custom_permanent(&mut state, ALICE, tamiyo_def);
    let counterspell = in_graveyard(&mut state, ALICE, "Counterspell");

    activate_ability(
        &mut state,
        ALICE,
        tamiyo,
        1,
        vec![object(counterspell)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(hand(&state, ALICE).contains(&counterspell));
}

#[test]
fn tamiyo_plus_two_gives_creatures_an_attack_trigger() {
    let mut state = game();
    let tamiyo_def = super::card_by_name("Tamiyo, Inquisitive Student")
        .unwrap()
        .back_face
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let tamiyo = super::tests_support::custom_permanent(&mut state, ALICE, tamiyo_def);
    let bear = permanent(&mut state, BOB, "Grizzly Bears");

    activate_ability(&mut state, ALICE, tamiyo, 0, vec![], &[]).unwrap();
    resolve(&mut state);

    assert!(state
        .effective_card(bear)
        .unwrap()
        .abilities
        .triggered_in(crate::game::zone::ZoneType::Battlefield)
        .iter()
        .any(|ability| matches!(ability.trigger, TriggerEvent::Attacks)));
}

#[test]
fn tamiyo_minus_seven_draws_half_the_library_and_removes_the_hand_limit() {
    let mut state = game();
    let tamiyo_def = super::card_by_name("Tamiyo, Inquisitive Student")
        .unwrap()
        .back_face
        .as_ref()
        .unwrap()
        .as_ref()
        .clone();
    let tamiyo = super::tests_support::custom_permanent(&mut state, ALICE, tamiyo_def);
    state.objects.get_mut(&tamiyo).unwrap().loyalty_counters = 7;
    in_library(
        &mut state,
        ALICE,
        &["Island", "Island", "Island", "Island", "Island"],
    );

    activate_ability(&mut state, ALICE, tamiyo, 2, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(hand(&state, ALICE).len(), 3);
    assert_eq!(state.get_player(ALICE).unwrap().maximum_hand_size, None);
}
