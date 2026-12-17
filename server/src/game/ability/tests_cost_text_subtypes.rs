use super::*;
use crate::game::card::CardType;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;

const FOOD: &str = "Food";

fn foods(count: u32) -> AbilityCost {
    AbilityCost::Sacrifice {
        count,
        filters: vec![Filter::HasSubtype(FOOD.into())],
    }
}

#[test]
fn sacrificing_a_permanent_with_a_subtype_names_the_subtype() {
    assert_eq!(foods(1).text(), "Sacrifice a Food");
    assert_eq!(foods(3).text(), "Sacrifice 3 Foods");
}

#[test]
fn a_subtype_that_starts_with_a_capital_vowel_takes_an() {
    let cost = AbilityCost::Sacrifice {
        count: 1,
        filters: vec![Filter::HasSubtype("Insect".into())],
    };
    assert_eq!(cost.text(), "Sacrifice an Insect");
}

#[test]
fn sacrificing_a_creature_other_than_the_source_reads_another() {
    let cost = AbilityCost::Sacrifice {
        count: 1,
        filters: vec![
            Filter::Extended(ExtendedFilter::CardType(CardType::Creature)),
            Filter::Extended(ExtendedFilter::OtherThanSource),
        ],
    };
    assert_eq!(cost.text(), "Sacrifice another creature");
}
