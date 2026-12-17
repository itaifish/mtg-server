use super::AbilityCost;
use crate::game::counter::CounterType;

const SYLEX_COUNTERS: u32 = 10;

fn oil() -> CounterType {
    CounterType::Named("oil".into())
}

#[test]
fn a_discard_cost_counts_its_cards() {
    assert_eq!(AbilityCost::Discard(1).text(), "Discard a card");
    assert_eq!(AbilityCost::Discard(2).text(), "Discard 2 cards");
}

#[test]
fn a_counter_removed_from_the_source_is_named_as_a_card_prints_it() {
    let cost = AbilityCost::RemoveCounters {
        counter: CounterType::plus_one_plus_one(),
        count: 1,
    };

    assert_eq!(cost.text(), "Remove a +1/+1 counter from this permanent");
}

#[test]
fn counters_removed_from_among_permanents_are_counted() {
    let one = AbilityCost::RemoveCountersAmong {
        counter: oil(),
        count: 1,
    };
    let many = AbilityCost::RemoveCountersAmong {
        counter: oil(),
        count: SYLEX_COUNTERS,
    };

    assert_eq!(
        one.text(),
        "Remove an oil counter from among permanents you control"
    );
    assert_eq!(
        many.text(),
        "Remove 10 oil counters from among permanents you control"
    );
}

// CR 606.4: a loyalty cost is printed "+N", "-N" or "0".
#[test]
fn a_loyalty_cost_of_zero_has_no_sign() {
    assert_eq!(AbilityCost::Loyalty(2).text(), "+2");
    assert_eq!(AbilityCost::Loyalty(0).text(), "0");
    assert_eq!(AbilityCost::Loyalty(-4).text(), "-4");
}
