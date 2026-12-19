use super::{XCost, ANY_X, NO_X};
use crate::engine::actions::tests_support::registered;
use crate::game::ability::AbilityCost;
use crate::game::mana::{ManaCost, ManaSymbol};

const MARCH: &str = "March of Otherworldly Light";
const TOXIC_DELUGE: &str = "Toxic Deluge";
const BOLT: &str = "Lightning Bolt";

fn mana(symbols: &[ManaSymbol]) -> AbilityCost {
    AbilityCost::Mana(ManaCost {
        symbols: symbols.to_vec(),
    })
}

#[test]
fn a_spell_with_x_in_its_mana_cost_has_x() {
    assert_eq!(XCost::of_spell(&registered(MARCH)), XCost::With);
}

/// Toxic Deluge pays X life, so X is announced with no `{X}` in its cost.
#[test]
fn a_spell_that_announces_x_has_x() {
    assert_eq!(XCost::of_spell(&registered(TOXIC_DELUGE)), XCost::With);
}

#[test]
fn a_spell_with_no_x_has_none() {
    assert_eq!(XCost::of_spell(&registered(BOLT)), XCost::Without);
}

#[test]
fn an_ability_has_x_only_when_a_mana_cost_has_x() {
    let with_x = [AbilityCost::TapSelf, mana(&[ManaSymbol::X])];
    let without_x = [AbilityCost::TapSelf, mana(&[ManaSymbol::Generic(1)])];

    assert_eq!(XCost::of_ability(&with_x), XCost::With);
    assert_eq!(XCost::of_ability(&without_x), XCost::Without);
}

#[test]
fn a_target_is_checked_with_the_largest_x_only_when_there_is_x() {
    assert_eq!(XCost::With.unannounced(), ANY_X);
    assert_eq!(XCost::Without.unannounced(), NO_X);
}
