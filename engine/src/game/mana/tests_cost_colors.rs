use super::*;

fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

#[test]
fn colors_come_from_colored_symbols_in_wubrg_order() {
    let symbols = [
        ManaSymbol::Generic(1),
        ManaSymbol::Colored(Color::Red),
        ManaSymbol::Colored(Color::White),
    ];

    assert_eq!(cost(&symbols).colors(), [Color::White, Color::Red]);
}

#[test]
fn hybrid_and_phyrexian_symbols_give_each_of_their_colors() {
    let symbols = [
        ManaSymbol::Hybrid(Color::Black, Color::Green),
        ManaSymbol::Phyrexian(Color::Blue),
    ];

    assert_eq!(
        cost(&symbols).colors(),
        [Color::Blue, Color::Black, Color::Green]
    );
}

#[test]
fn generic_and_colorless_symbols_give_no_color() {
    let symbols = [ManaSymbol::Generic(2), ManaSymbol::Colorless, ManaSymbol::X];

    assert!(cost(&symbols).colors().is_empty());
}
