use super::{Color, ManaCost, ManaSymbol};

const GENERIC_AMOUNT: u32 = 12;

#[test]
fn colors_use_their_cr_letters() {
    let letters: Vec<String> = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ]
    .iter()
    .map(Color::to_string)
    .collect();
    assert_eq!(letters, ["W", "U", "B", "R", "G"]);
}

#[test]
fn every_symbol_kind_prints_in_cr_notation() {
    let cases = [
        (ManaSymbol::Colored(Color::Red), "{R}"),
        (ManaSymbol::Generic(GENERIC_AMOUNT), "{12}"),
        (ManaSymbol::Generic(0), "{0}"),
        (ManaSymbol::Colorless, "{C}"),
        (ManaSymbol::Hybrid(Color::White, Color::Blue), "{W/U}"),
        (ManaSymbol::MonocoloredHybrid(Color::Black), "{2/B}"),
        (ManaSymbol::ColorlessHybrid(Color::Green), "{C/G}"),
        (ManaSymbol::Phyrexian(Color::Blue), "{U/P}"),
        (
            ManaSymbol::HybridPhyrexian(Color::Green, Color::White),
            "{G/W/P}",
        ),
        (ManaSymbol::Snow, "{S}"),
        (ManaSymbol::X, "{X}"),
    ];
    for (symbol, expected) in cases {
        assert_eq!(symbol.to_string(), expected, "{symbol:?}");
    }
}

#[test]
fn cost_prints_its_symbols_in_order() {
    let cost = ManaCost {
        symbols: vec![
            ManaSymbol::X,
            ManaSymbol::Generic(1),
            ManaSymbol::Colored(Color::Red),
            ManaSymbol::Colored(Color::Red),
        ],
    };
    assert_eq!(cost.to_string(), "{X}{1}{R}{R}");
    assert_eq!(cost.symbol_strings(), ["{X}", "{1}", "{R}", "{R}"]);
}

#[test]
fn empty_cost_prints_nothing() {
    let cost = ManaCost { symbols: vec![] };
    assert_eq!(cost.to_string(), "");
    assert!(cost.symbol_strings().is_empty());
}
