use mtg_engine::game::mana::{Color, ManaCost, ManaSymbol, ManaType};

use super::{assignment, payable, Source, Supply};

fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

fn supply(pool: &[ManaType], sources: Vec<Source>, life: i64) -> Supply {
    Supply {
        pool: pool.to_vec(),
        sources,
        life,
    }
}

fn single(mana: &[ManaType]) -> Source {
    Source {
        bundles: mana.iter().map(|mana| vec![*mana]).collect(),
    }
}

#[test]
fn a_dual_land_pays_either_color_but_not_both() {
    let dual = || single(&[ManaType::Red, ManaType::White]);
    let red_white = cost(&[
        ManaSymbol::Colored(Color::Red),
        ManaSymbol::Colored(Color::White),
    ]);
    assert!(!payable(&red_white, 0, &supply(&[], vec![dual()], 20)).expect("modeled"));
    assert!(payable(&red_white, 0, &supply(&[], vec![dual(), dual()], 20)).expect("modeled"));
}

#[test]
fn a_phyrexian_symbol_is_paid_with_life_only_when_the_life_is_there() {
    let phyrexian = cost(&[ManaSymbol::Phyrexian(Color::Black)]);
    assert!(payable(&phyrexian, 0, &supply(&[], vec![], 2)).expect("modeled"));
    assert!(!payable(&phyrexian, 0, &supply(&[], vec![], 1)).expect("modeled"));
}

#[test]
fn a_source_that_adds_three_mana_pays_three_generic() {
    let tower = Source {
        bundles: vec![vec![ManaType::Colorless; 3]],
    };
    let three = cost(&[ManaSymbol::Generic(3)]);
    assert!(payable(&three, 0, &supply(&[], vec![tower], 0)).expect("modeled"));
}

#[test]
fn x_counts_against_the_mana() {
    let x = cost(&[ManaSymbol::X, ManaSymbol::Colored(Color::Red)]);
    let pool = [ManaType::Red, ManaType::Red, ManaType::Blue];
    assert!(payable(&x, 2, &supply(&pool, vec![], 0)).expect("modeled"));
    assert!(!payable(&x, 3, &supply(&pool, vec![], 0)).expect("modeled"));
}

#[test]
fn snow_mana_is_not_modeled() {
    assert!(payable(&cost(&[ManaSymbol::Snow]), 0, &supply(&[], vec![], 0)).is_err());
}

#[test]
fn the_assignment_pays_each_symbol_from_the_pool() {
    let spell = cost(&[ManaSymbol::Generic(1), ManaSymbol::Colored(Color::Red)]);
    let payments = assignment(&spell, 0, &[ManaType::Red, ManaType::Blue], 0)
        .expect("modeled")
        .expect("the pool pays");
    assert_eq!(payments[0].paid_with, vec![ManaType::Blue]);
    assert_eq!(payments[1].paid_with, vec![ManaType::Red]);
}
