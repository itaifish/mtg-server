use super::*;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};

#[test]
fn costs_render_in_printed_order() {
    let costs = vec![
        AbilityCost::TapSelf,
        AbilityCost::PayLife(1),
        AbilityCost::SacrificeSelf,
    ];
    assert_eq!(
        costs_text(&costs),
        "{T}, Pay 1 life, Sacrifice this permanent"
    );
}

#[test]
fn only_object_choices_are_choices_the_player_makes() {
    assert!(!AbilityCost::TapSelf.needs_choice());
    assert!(!AbilityCost::PayLife(1).needs_choice());
    assert!(AbilityCost::Discard(1).needs_choice());
    assert!(AbilityCost::Sacrifice {
        count: 1,
        filters: vec![],
    }
    .needs_choice());
}

#[test]
fn only_payment_covers_colored_and_colorless_symbols() {
    let colored = ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Red)],
    };
    assert_eq!(
        only_payment(&colored),
        Some(vec![SymbolPayment {
            paid_with: vec![ManaType::Red]
        }])
    );

    let generic = ManaCost {
        symbols: vec![ManaSymbol::Generic(2)],
    };
    assert_eq!(only_payment(&generic), None);
}

#[test]
fn loyalty_costs_render_with_their_sign() {
    assert_eq!(AbilityCost::Loyalty(2).text(), "+2");
    assert_eq!(AbilityCost::Loyalty(-4).text(), "-4");
}
