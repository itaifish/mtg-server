use super::{CounterKind, CounterType};
use crate::game::ability::chosen_color_counter;
use crate::game::continuous::chosen_number_counter;
use crate::game::mana::Color;

const CHOSEN_NUMBER: u32 = 3;

#[test]
fn a_power_and_toughness_counter_shows_its_change() {
    let counter = CounterType::minus_one_minus_one();

    assert_eq!(counter.kind(), CounterKind::PowerToughness);
    assert_eq!(counter.display_label(), "-1/-1");
}

#[test]
fn a_keyword_counter_is_a_keyword() {
    assert_eq!(CounterType::FirstStrike.kind(), CounterKind::Keyword);
    assert_eq!(CounterType::Stun.kind(), CounterKind::Stun);
}

#[test]
fn a_chosen_color_counter_names_the_color() {
    let counter = chosen_color_counter(Color::Red);

    assert_eq!(counter.kind(), CounterKind::ChosenColor);
    assert_eq!(counter.display_label(), "Red");
    assert_eq!(counter.chosen_color(), Some(Color::Red));
    assert!(counter.is_record());
}

#[test]
fn a_chosen_number_counter_shows_the_number() {
    let counter = chosen_number_counter(CHOSEN_NUMBER);

    assert_eq!(counter.kind(), CounterKind::ChosenNumber);
    assert_eq!(counter.display_label(), CHOSEN_NUMBER.to_string());
}

#[test]
fn a_named_counter_keeps_its_name_and_is_no_record() {
    let counter = CounterType::Named("charge".into());

    assert_eq!(counter.kind(), CounterKind::Named);
    assert_eq!(counter.display_label(), "charge");
    assert_eq!(counter.chosen_color(), None);
    assert!(!counter.is_record());
}
