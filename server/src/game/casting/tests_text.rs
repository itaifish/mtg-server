use super::AlternativeCost;
use crate::game::ability::AbilityCost;
use crate::game::card::CardType;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;
use crate::game::mana::{Color, ManaCost, ManaSymbol};

const ARTIFACTS: u32 = 3;

fn artifact() -> Vec<Filter> {
    vec![Filter::Extended(ExtendedFilter::CardType(
        CardType::Artifact,
    ))]
}

#[test]
fn an_alternative_cost_reads_as_its_label_and_mana() {
    let dash = AlternativeCost::dash(ManaCost {
        symbols: vec![ManaSymbol::Generic(1), ManaSymbol::Colored(Color::Red)],
    });

    assert_eq!(dash.text(), "Dash {1}{R}");
}

#[test]
fn a_sacrifice_cost_reads_as_what_it_sacrifices() {
    assert_eq!(
        AlternativeCost::sacrifice(ARTIFACTS, artifact()).text(),
        "Sacrifice 3 artifacts"
    );
}

#[test]
fn an_exile_from_graveyard_cost_names_the_card_type() {
    let cost = AbilityCost::ExileFromGraveyard {
        count: ARTIFACTS,
        filters: artifact(),
    };

    assert_eq!(cost.text(), "Exile 3 artifact cards from your graveyard");
}
