use mtg_engine::game::ability::{chosen_color_counter, EXILED_WITH_COUNTER_PREFIX};
use mtg_engine::game::counter::CounterType;
use mtg_engine::game::mana::Color;
use mtg_engine::game::state::tests_helper::{add_creature, two_player_game};
use mtg_server_sdk::model as api;

use super::game_state_output;

const ALICE: &str = "alice";
const TWO: u32 = 2;
const LINKED_CARD_ID: u32 = 7;

fn counters_of(counters: Vec<CounterType>) -> Vec<api::CounterInfo> {
    let mut state = two_player_game();
    let creature = add_creature(&mut state, ALICE, 2, 2);
    let card = state.objects.get_mut(&creature).unwrap();
    for counter in counters {
        card.add_counters(counter, TWO);
    }
    game_state_output(&state, Some(ALICE))
        .battlefield
        .unwrap()
        .into_iter()
        .find(|permanent| permanent.object_id == creature as i64)
        .unwrap()
        .counters
}

#[test]
fn a_plus_one_counter_has_a_kind_a_label_and_its_change() {
    let [info] = counters_of(vec![CounterType::plus_one_plus_one()])
        .try_into()
        .unwrap();

    assert_eq!(info.kind, api::CounterKind::PowerToughness);
    assert_eq!(info.label, "+1/+1");
    assert_eq!(info.power_delta, Some(1));
    assert_eq!(info.toughness_delta, Some(1));
    assert_eq!(info.count, TWO as i32);
    assert_eq!(info.chosen_color, None);
}

#[test]
fn the_old_field_keeps_its_form_for_the_current_client() {
    let [info] = counters_of(vec![CounterType::minus_one_minus_one()])
        .try_into()
        .unwrap();

    assert_eq!(
        info.counter_type,
        "PowerToughness(PtModifier { power: -1, toughness: -1 })"
    );
}

#[test]
fn a_chosen_color_is_a_field_of_the_counter() {
    let [info] = counters_of(vec![chosen_color_counter(Color::Red)])
        .try_into()
        .unwrap();

    assert_eq!(info.kind, api::CounterKind::ChosenColor);
    assert_eq!(info.label, "Red");
    assert_eq!(info.chosen_color, Some(api::CardColor::Red));
    assert_eq!(info.power_delta, None);
}

#[test]
fn keyword_named_and_linked_counters_have_their_kinds() {
    let linked = CounterType::Named(format!("{EXILED_WITH_COUNTER_PREFIX}{LINKED_CARD_ID}"));
    let infos = counters_of(vec![
        CounterType::Flying,
        CounterType::Named("oil".into()),
        linked,
    ]);

    let kinds: Vec<(api::CounterKind, String)> = infos
        .into_iter()
        .map(|info| (info.kind, info.label))
        .collect();
    assert_eq!(
        kinds,
        vec![
            (api::CounterKind::Keyword, "flying".to_string()),
            (api::CounterKind::Named, "oil".to_string()),
            (api::CounterKind::LinkedCard, "exiled card".to_string()),
        ]
    );
}
