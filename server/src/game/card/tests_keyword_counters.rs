use super::{CardDefinition, CardInstance, CardType, KEYWORD_COUNTERS};
use crate::game::counter::CounterType;
use crate::game::keyword::Keyword;

const OWNER: &str = "player1";

fn creature() -> CardInstance {
    CardInstance::new(
        1,
        OWNER,
        CardDefinition {
            name: "Test Creature".into(),
            card_types: vec![CardType::Creature],
            power: Some(1),
            toughness: Some(1),
            ..Default::default()
        },
    )
}

#[test]
fn keyword_counter_grants_its_keyword() {
    let mut card = creature();
    assert!(!card.has_keyword(&Keyword::Flying));

    card.add_counters(CounterType::Flying, 1);

    assert!(card.has_keyword(&Keyword::Flying));
    assert!(!card.has_keyword(&Keyword::Reach));
}

#[test]
fn keyword_is_lost_when_the_last_counter_is_removed() {
    let mut card = creature();
    card.add_counters(CounterType::Lifelink, 2);

    card.remove_counters(&CounterType::Lifelink, 1);
    assert!(card.has_keyword(&Keyword::Lifelink));

    card.remove_counters(&CounterType::Lifelink, 1);
    assert!(!card.has_keyword(&Keyword::Lifelink));
}

#[test]
fn printed_keyword_does_not_need_a_counter() {
    let mut card = creature();
    card.keywords.insert(Keyword::Vigilance, 1);

    assert!(card.has_keyword(&Keyword::Vigilance));
}

#[test]
fn counter_that_is_not_a_keyword_counter_grants_no_keyword() {
    let mut card = creature();
    card.add_counters(CounterType::Stun, 1);
    card.add_counters(CounterType::plus_one_plus_one(), 1);

    for (_, keyword) in &KEYWORD_COUNTERS {
        assert!(!card.has_keyword(keyword), "{keyword:?}");
    }
}

#[test]
fn haste_counter_removes_summoning_sickness() {
    let mut card = creature();
    assert!(card.is_summoning_sick());

    card.add_counters(CounterType::Haste, 1);

    assert!(!card.is_summoning_sick());
}

#[test]
fn every_table_entry_is_a_keyword_counter_and_grants_its_keyword() {
    for (counter, keyword) in &KEYWORD_COUNTERS {
        assert!(counter.grants_keyword(), "{counter:?}");

        let mut card = creature();
        card.add_counters(counter.clone(), 1);

        assert!(card.has_keyword(keyword), "{counter:?} -> {keyword:?}");
    }
}

#[test]
fn table_names_each_counter_and_each_keyword_once() {
    for (index, (counter, keyword)) in KEYWORD_COUNTERS.iter().enumerate() {
        for (other_counter, other_keyword) in &KEYWORD_COUNTERS[index + 1..] {
            assert_ne!(counter, other_counter);
            assert_ne!(keyword, other_keyword);
        }
    }
}
