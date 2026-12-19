use super::tests_blink_support::{cast_way, is_creature, paid, resolve_all};
use super::tests_support::{
    add_mana, answer, cast, game, go_to_end_step, in_hand, in_library, object, permanent, ALICE,
    BOB,
};
use crate::engine::actions::activate_ability;
use crate::engine::actions::tests_support::keep_trigger_order;
use crate::game::casting::CastWay;
use crate::game::counter::CounterType;
use crate::game::mana::ManaType;
use crate::game::state::DecisionAnswer;

const BEARS: &str = "Grizzly Bears";
const PLUS_ONE: CounterType = CounterType::PowerToughness(crate::game::counter::PtModifier {
    power: 1,
    toughness: 1,
});

#[test]
fn solitude_evoke_exiles_a_creature_and_sacrifices_itself() {
    let mut state = game();
    let bear = permanent(&mut state, BOB, BEARS);
    let lion = in_hand(&mut state, ALICE, "Savannah Lions");
    let solitude = in_hand(&mut state, ALICE, "Solitude");
    add_mana(&mut state, ALICE, ManaType::White, 5);

    cast_way(&mut state, ALICE, solitude, CastWay::Alternative(0), vec![]);
    // CR 702.74a: the evoke cost exiles a white card from hand.
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(lion)]),
    );
    resolve_all(&mut state);
    keep_trigger_order(&mut state);
    // The enters ability exiles the bear and gives its controller life.
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve_all(&mut state);

    assert!(state.exile.contains(&bear));
    assert!(state.exile.contains(&lion));
    assert!(!state.battlefield.contains(&solitude));
    assert!(state.player_zones[ALICE].graveyard.contains(&solitude));
    assert_eq!(state.get_player(BOB).unwrap().life_total, 22);
}

#[test]
fn overlord_cast_for_its_impending_cost_is_not_a_creature_and_loses_a_time_counter_each_end_step() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains", "Plains"]);
    let overlord = in_hand(&mut state, ALICE, "Overlord of the Balemurk");
    add_mana(&mut state, ALICE, ManaType::Black, 2);

    cast_way(&mut state, ALICE, overlord, CastWay::Alternative(0), vec![]);
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&overlord));
    assert!(!is_creature(&state, overlord));
    assert_eq!(
        state.objects[&overlord].counter_count(&CounterType::Named("time".into())),
        5
    );
    assert!(state
        .effective_card(overlord)
        .unwrap()
        .card_types
        .contains(&crate::game::card::CardType::Enchantment));

    // Milling finds only lands, so there is nothing to return.

    go_to_end_step(&mut state);
    resolve_all(&mut state);
    assert_eq!(
        state.objects[&overlord].counter_count(&CounterType::Named("time".into())),
        4
    );
}

#[test]
fn overlord_milling_four_can_return_a_non_avatar_creature() {
    let mut state = game();
    let bear = in_library(
        &mut state,
        ALICE,
        &["Plains", "Plains", "Plains", "Grizzly Bears"],
    )[3];
    let overlord = in_hand(&mut state, ALICE, "Overlord of the Balemurk");
    add_mana(&mut state, ALICE, ManaType::Black, 5);

    cast_way(&mut state, ALICE, overlord, CastWay::Normal, vec![]);
    resolve_all(&mut state);
    assert!(is_creature(&state, overlord));
    assert!(state.player_zones[ALICE].graveyard.contains(&bear));

    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(bear)]),
    );
    resolve_all(&mut state);
    assert!(state.player_zones[ALICE].hand.contains(&bear));
}

#[test]
fn overlord_does_not_return_an_avatar_or_a_land() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains", "Plains"]);
    let overlord = in_hand(&mut state, ALICE, "Overlord of the Balemurk");
    add_mana(&mut state, ALICE, ManaType::Black, 5);

    cast_way(&mut state, ALICE, overlord, CastWay::Normal, vec![]);
    resolve_all(&mut state);
    assert!(state.pending_decision.is_none());
}

#[test]
fn emperor_adapts_only_when_it_has_no_plus_one_counters() {
    let mut state = game();
    let emperor = permanent(&mut state, ALICE, "Emperor of Bones");
    add_mana(&mut state, ALICE, ManaType::Black, 4);
    let payment = [paid(ManaType::Black, 1), paid(ManaType::Black, 1)];

    activate_ability(&mut state, ALICE, emperor, 0, vec![], &payment).unwrap();
    resolve_all(&mut state);
    assert_eq!(state.objects[&emperor].counter_count(&PLUS_ONE), 2);

    activate_ability(&mut state, ALICE, emperor, 0, vec![], &payment).unwrap();
    resolve_all(&mut state);
    // CR 701.46a: adapt does nothing while a +1/+1 counter is there.
    assert_eq!(state.objects[&emperor].counter_count(&PLUS_ONE), 2);
}

#[test]
fn emperor_exiles_a_graveyard_card_and_returns_it_with_finality_and_haste() {
    let mut state = game();
    let emperor = permanent(&mut state, ALICE, "Emperor of Bones");
    let dead = in_hand(&mut state, BOB, BEARS);
    state.player_zones.get_mut(BOB).unwrap().hand.remove(&dead);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .graveyard
        .push(dead);
    state.advance_phase();
    crate::engine::actions::pass_priority(&mut state, ALICE).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![object(dead)]),
    );
    resolve_all(&mut state);
    assert!(state.exile.contains(&dead));

    add_mana(&mut state, ALICE, ManaType::Black, 2);
    let payment = [paid(ManaType::Black, 1), paid(ManaType::Black, 1)];
    activate_ability(&mut state, ALICE, emperor, 0, vec![], &payment).unwrap();
    resolve_all(&mut state);
    assert!(state.battlefield.contains(&dead));
    assert_eq!(state.objects[&dead].controller(), ALICE);
    assert_eq!(
        state.objects[&dead].counter_count(&CounterType::Finality),
        1
    );
    assert!(state.has_effective_keyword(dead, &crate::game::keyword::Keyword::Haste));

    go_to_end_step(&mut state);
    resolve_all(&mut state);
    // CR 122.1h: the finality counter exiles it instead of letting it die.
    assert!(state.exile.contains(&dead));
    assert!(!state.player_zones[ALICE].graveyard.contains(&dead));
}

#[test]
fn quantum_riddler_draws_one_on_entry_and_one_more_with_a_small_hand() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains"; 8]);
    let riddler = in_hand(&mut state, ALICE, "Quantum Riddler");
    add_mana(&mut state, ALICE, ManaType::Blue, 5);

    cast_way(&mut state, ALICE, riddler, CastWay::Normal, vec![]);
    resolve_all(&mut state);
    // Empty hand as the trigger resolves: the replacement adds one card.
    assert_eq!(state.player_zones[ALICE].hand.len(), 2);

    state.player_zones.get_mut(ALICE).unwrap().hand.clear();
    let one = in_hand(&mut state, ALICE, "Plains");
    state.player_zones.get_mut(ALICE).unwrap().hand.insert(one);
    let before = state.player_zones[ALICE].hand.len();
    let drawn = state.draw_cards(ALICE, 1);
    assert_eq!(drawn, 2);
    assert_eq!(state.player_zones[ALICE].hand.len(), before + 2);
}

#[test]
fn quantum_riddler_has_no_extra_draw_with_two_cards_in_hand() {
    let mut state = game();
    let riddler = permanent(&mut state, ALICE, "Quantum Riddler");
    let _ = riddler;
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains"]);
    let one = in_hand(&mut state, ALICE, "Plains");
    let two = in_hand(&mut state, ALICE, "Plains");
    assert_eq!(state.draw_cards(ALICE, 1), 1);
    let _ = (one, two);
}

#[test]
fn quantum_riddler_warps_and_is_exiled_at_the_next_end_step() {
    let mut state = game();
    in_library(&mut state, ALICE, &["Plains", "Plains", "Plains", "Plains"]);
    let riddler = in_hand(&mut state, ALICE, "Quantum Riddler");
    add_mana(&mut state, ALICE, ManaType::Blue, 2);

    cast_way(&mut state, ALICE, riddler, CastWay::Alternative(0), vec![]);
    resolve_all(&mut state);
    // The warp trigger draws with an empty hand, so two cards.
    assert_eq!(state.player_zones[ALICE].hand.len(), 2);
    assert!(state.battlefield.contains(&riddler));

    go_to_end_step(&mut state);
    resolve_all(&mut state);
    assert!(state.exile.contains(&riddler));
}

#[test]
fn witch_enchanter_destroys_an_artifact_or_enchantment_an_opponent_controls() {
    let mut state = game();
    let artifact = permanent(&mut state, BOB, "Mox Opal");
    let witch = in_hand(&mut state, ALICE, "Witch Enchanter");
    add_mana(&mut state, ALICE, ManaType::White, 4);
    cast(&mut state, ALICE, witch, vec![]).unwrap();
    resolve_all(&mut state);
    assert!(!state.battlefield.contains(&artifact));
    assert!(state.player_zones[BOB].graveyard.contains(&artifact));
}

#[test]
fn boggart_trawler_exiles_a_players_graveyard() {
    let mut state = game();
    let dead = in_hand(&mut state, BOB, BEARS);
    state.player_zones.get_mut(BOB).unwrap().hand.remove(&dead);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .graveyard
        .push(dead);
    let trawler = in_hand(&mut state, ALICE, "Boggart Trawler");
    add_mana(&mut state, ALICE, ManaType::Black, 3);
    cast(&mut state, ALICE, trawler, vec![]).unwrap();
    resolve_all(&mut state);
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(vec![crate::game::stack::SpellTarget::Player(BOB.into())]),
    );
    resolve_all(&mut state);
    assert!(state.exile.contains(&dead));
    assert!(state.player_zones[BOB].graveyard.is_empty());
}

#[test]
fn pest_control_destroys_only_nonland_permanents_with_mana_value_one_or_less() {
    let mut state = game();
    let lion = permanent(&mut state, BOB, "Savannah Lions");
    let bear = permanent(&mut state, BOB, BEARS);
    let opal = permanent(&mut state, BOB, "Mox Opal");
    let control = in_hand(&mut state, ALICE, "Pest Control");
    add_mana(&mut state, ALICE, ManaType::White, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    cast(&mut state, ALICE, control, vec![]).unwrap();
    resolve_all(&mut state);
    assert!(!state.battlefield.contains(&lion));
    assert!(!state.battlefield.contains(&opal));
    assert!(state.battlefield.contains(&bear));
}

#[test]
fn pest_control_cycles_for_two_mana() {
    let mut state = game();
    let top = in_library(&mut state, ALICE, &["Plains"])[0];
    let control = in_hand(&mut state, ALICE, "Pest Control");
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    let payment = [paid(ManaType::Colorless, 2)];
    activate_ability(&mut state, ALICE, control, 0, vec![], &payment).unwrap();
    assert!(state.player_zones[ALICE].graveyard.contains(&control));
    resolve_all(&mut state);
    assert!(state.player_zones[ALICE].hand.contains(&top));
}
