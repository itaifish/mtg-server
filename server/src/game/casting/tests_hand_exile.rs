use super::{AlternativeCost, AlternativeCostKind, CostComponent};
use crate::game::mana::Color;
use crate::game::zone::ZoneType;

#[test]
fn evoke_by_exiling_costs_no_mana_and_one_card_from_the_hand() {
    let cost = AlternativeCost::evoke_by_exiling(vec![Color::White]);

    assert_eq!(cost.kind, AlternativeCostKind::Evoke);
    assert!(cost.mana.symbols.is_empty());
    assert_eq!(cost.from_zone, ZoneType::Hand);
    assert_eq!(
        cost.components,
        vec![CostComponent::ExileFromHand {
            colors: vec![Color::White]
        }]
    );
}

#[test]
fn evoke_by_exiling_names_the_card_it_exiles() {
    let cost = AlternativeCost::evoke_by_exiling(vec![Color::White]);

    assert_eq!(cost.text(), "Evoke: Exile a white card from your hand");
}

#[test]
fn a_hand_exile_cost_names_each_color_it_accepts() {
    let cost = AlternativeCost::evoke_by_exiling(vec![Color::Blue, Color::Black]);

    assert_eq!(
        cost.text(),
        "Evoke: Exile a blue or black card from your hand"
    );
}

#[test]
fn a_hand_exile_cost_exiles_nothing_from_the_graveyard() {
    let component = CostComponent::ExileFromHand {
        colors: vec![Color::White],
    };

    assert_eq!(component.exile_requirement(), None);
}
