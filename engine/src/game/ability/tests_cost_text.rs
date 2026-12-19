use super::*;
use crate::game::card::CardType;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;

#[test]
fn sacrificing_one_creature_reads_as_printed() {
    let cost = AbilityCost::Sacrifice {
        count: 1,
        filters: vec![Filter::Extended(ExtendedFilter::CardType(
            CardType::Creature,
        ))],
    };
    assert_eq!(cost.text(), "Sacrifice a creature");
}

#[test]
fn sacrificing_an_artifact_takes_an() {
    let cost = AbilityCost::Sacrifice {
        count: 1,
        filters: vec![Filter::HasType("Artifact".into())],
    };
    assert_eq!(cost.text(), "Sacrifice an artifact");
}

#[test]
fn sacrificing_several_permanents_is_plural() {
    let cost = AbilityCost::Sacrifice {
        count: 2,
        filters: vec![],
    };
    assert_eq!(cost.text(), "Sacrifice 2 permanents");
}
