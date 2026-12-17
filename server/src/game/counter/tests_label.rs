use super::CounterType;

#[test]
fn a_power_and_toughness_counter_is_named_by_its_change() {
    assert_eq!(CounterType::plus_one_plus_one().label(), "+1/+1");
    assert_eq!(CounterType::minus_one_minus_one().label(), "-1/-1");
}

#[test]
fn a_named_counter_keeps_its_name() {
    assert_eq!(CounterType::Named("oil".into()).label(), "oil");
}

#[test]
fn a_keyword_counter_is_named_in_lowercase_words() {
    assert_eq!(CounterType::FirstStrike.label(), "first strike");
    assert_eq!(CounterType::Stun.label(), "stun");
}
