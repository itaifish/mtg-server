use crate::game::ability::AbilityCost;
use crate::game::card::CardDefinition;
use crate::game::mana::{ManaCost, ManaSymbol};

/// CR 107.3: X is 0 for a spell or ability whose cost has no X.
pub(crate) const NO_X: u32 = 0;
/// CR 601.2b, 601.2c: X is announced before the targets are chosen. Before
/// that, a target restricted by X is checked with the largest X, so it is
/// offered when some X makes it legal.
pub(crate) const ANY_X: u32 = u32::MAX;

/// CR 107.3: whether the cost of a spell or ability has X.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum XCost {
    Without,
    With,
}

impl XCost {
    /// A spell has X when its mana cost has `{X}` or it announces an X
    /// that its cost does not show.
    pub(crate) fn of_spell(definition: &CardDefinition) -> Self {
        Self::of_mana(
            definition.mana_cost.as_ref(),
            definition.casting.announces_x,
        )
    }

    pub(crate) fn of_ability(costs: &[AbilityCost]) -> Self {
        let has_x = costs.iter().any(|cost| match cost {
            AbilityCost::Mana(mana) => mana.symbols.contains(&ManaSymbol::X),
            _ => false,
        });
        Self::from_flag(has_x)
    }

    pub(crate) fn of_mana(cost: Option<&ManaCost>, announces_x: bool) -> Self {
        let has_x = cost.is_some_and(|cost| cost.symbols.contains(&ManaSymbol::X));
        Self::from_flag(announces_x || has_x)
    }

    /// The X a target is checked with before X is announced.
    pub(crate) fn unannounced(self) -> u32 {
        match self {
            Self::Without => NO_X,
            Self::With => ANY_X,
        }
    }

    fn from_flag(has_x: bool) -> Self {
        if has_x {
            Self::With
        } else {
            Self::Without
        }
    }
}

#[cfg(test)]
#[path = "tests_x_cost.rs"]
mod tests;
