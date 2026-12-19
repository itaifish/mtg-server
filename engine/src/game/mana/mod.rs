use std::fmt;

use serde::{Deserialize, Serialize};

mod pool;

pub use pool::{ManaPool, ManaPoolSlot, PaymentError, SymbolPayment};

/// CR 105.1: white, blue, black, red and green, in that order.
const COLOR_ORDER: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

/// CR 105
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Color {
    White,
    Blue,
    Black,
    Red,
    Green,
}

impl Color {
    /// CR 105.1: the color's name, used by protection qualities.
    pub fn name(self) -> &'static str {
        match self {
            Self::White => "white",
            Self::Blue => "blue",
            Self::Black => "black",
            Self::Red => "red",
            Self::Green => "green",
        }
    }
}

/// CR 107.4a: the letter that stands for the color in a mana symbol.
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::White => "W",
            Self::Blue => "U",
            Self::Black => "B",
            Self::Red => "R",
            Self::Green => "G",
        })
    }
}

/// CR 107.4
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaSymbol {
    /// CR 107.4a: {W}, {U}, {B}, {R}, {G}
    Colored(Color),
    /// CR 107.4b: {1}, {2}, etc. Generic mana, payable with any type.
    Generic(u32),
    /// CR 107.4c: {C} Colorless mana, payable only with colorless mana.
    Colorless,
    /// CR 107.4e: {W/U}, {B/R}, etc. Payable with either color.
    Hybrid(Color, Color),
    /// CR 107.4e: {2/W}, {2/B}, etc. Payable with one colored or two of any.
    MonocoloredHybrid(Color),
    /// CR 107.4e: {C/W}, {C/R}, etc. Payable with colorless or one colored.
    ColorlessHybrid(Color),
    /// CR 107.4f: {W/P}, {U/P}, etc. Payable with one colored mana or 2 life.
    Phyrexian(Color),
    /// CR 107.4f: {W/U/P}, {B/R/P}, etc. Payable with either color or 2 life.
    HybridPhyrexian(Color, Color),
    /// CR 107.4h: {S} Snow mana, payable with mana from a snow source.
    Snow,
    /// CR 107.3: {X} Variable mana.
    X,
}

impl ManaSymbol {
    /// CR 202.2: the colors the symbol gives an object.
    pub fn colors(self) -> Vec<Color> {
        match self {
            Self::Colored(color)
            | Self::MonocoloredHybrid(color)
            | Self::ColorlessHybrid(color)
            | Self::Phyrexian(color) => vec![color],
            Self::Hybrid(a, b) | Self::HybridPhyrexian(a, b) => vec![a, b],
            Self::Generic(_) | Self::Colorless | Self::Snow | Self::X => vec![],
        }
    }
}

/// CR 107.4: the symbol as printed, for example `{1}`, `{R}` or `{W/U}`.
impl fmt::Display for ManaSymbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Colored(color) => write!(f, "{{{color}}}"),
            Self::Generic(amount) => write!(f, "{{{amount}}}"),
            Self::Colorless => f.write_str("{C}"),
            Self::Hybrid(a, b) => write!(f, "{{{a}/{b}}}"),
            Self::MonocoloredHybrid(color) => write!(f, "{{2/{color}}}"),
            Self::ColorlessHybrid(color) => write!(f, "{{C/{color}}}"),
            Self::Phyrexian(color) => write!(f, "{{{color}/P}}"),
            Self::HybridPhyrexian(a, b) => write!(f, "{{{a}/{b}/P}}"),
            Self::Snow => f.write_str("{S}"),
            Self::X => f.write_str("{X}"),
        }
    }
}

/// CR 202.1
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaCost {
    pub symbols: Vec<ManaSymbol>,
}

impl ManaCost {
    /// CR 202.3
    pub fn mana_value(&self) -> u32 {
        self.symbols
            .iter()
            .map(|s| match s {
                ManaSymbol::Colored(_) => 1,
                ManaSymbol::Generic(n) => *n,
                ManaSymbol::Colorless => 1,
                ManaSymbol::Hybrid(_, _) => 1,
                // CR 202.3e: counts as the larger component.
                ManaSymbol::MonocoloredHybrid(_) => 2,
                ManaSymbol::ColorlessHybrid(_) => 1,
                ManaSymbol::Phyrexian(_) => 1,
                ManaSymbol::HybridPhyrexian(_, _) => 1,
                ManaSymbol::Snow => 1,
                // CR 107.3g: X is 0 when the object is not on the stack.
                ManaSymbol::X => 0,
            })
            .sum()
    }

    /// CR 202.2: the colors of the mana symbols in the cost, in WUBRG
    /// order.
    pub fn colors(&self) -> Vec<Color> {
        COLOR_ORDER
            .into_iter()
            .filter(|color| {
                self.symbols
                    .iter()
                    .any(|symbol| symbol.colors().contains(color))
            })
            .collect()
    }

    /// Whether the two costs are the same. A {0} symbol adds no mana, so it
    /// is the same as no symbol.
    pub fn same_symbols(&self, other: &ManaCost) -> bool {
        let printed = |cost: &ManaCost| -> Vec<ManaSymbol> {
            cost.symbols
                .iter()
                .copied()
                .filter(|symbol| *symbol != ManaSymbol::Generic(0))
                .collect()
        };
        printed(self) == printed(other)
    }

    /// One CR 107.4 string per symbol, the form the API sends.
    pub fn symbol_strings(&self) -> Vec<String> {
        self.symbols.iter().map(ManaSymbol::to_string).collect()
    }
}

/// The whole cost as printed, for example `{1}{R}`.
impl fmt::Display for ManaCost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.symbols.iter().try_for_each(|symbol| symbol.fmt(f))
    }
}

/// CR 106.1b
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ManaType {
    White,
    Blue,
    Black,
    Red,
    Green,
    Colorless,
}

impl From<Color> for ManaType {
    fn from(color: Color) -> Self {
        match color {
            Color::White => Self::White,
            Color::Blue => Self::Blue,
            Color::Black => Self::Black,
            Color::Red => Self::Red,
            Color::Green => Self::Green,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManaProduction {
    pub mana_type: ManaType,
    pub amount: u32,
    /// `None` means unrestricted.
    pub restriction: Option<ManaRestriction>,
}

impl ManaProduction {
    pub fn new(mana_type: ManaType, amount: u32) -> Self {
        Self {
            mana_type,
            amount,
            restriction: None,
        }
    }
}

/// CR 106.6: a limit on how mana can be spent, or an effect on what the
/// mana is spent on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ManaRestriction {
    /// e.g., Ancient Ziggurat: "spend this mana only to cast creature spells"
    CreatureSpell,
    /// Eldrazi Temple: "spend this mana only to cast colorless Eldrazi
    /// spells or activate abilities of colorless Eldrazi."
    EldraziSpellOrAbility,
    /// Arena of Glory: "If that mana is spent on a creature spell, it gains
    /// haste until end of turn." The mana can pay for anything.
    HasteForCreatureSpell,
    /// Delighted Halfling: "Spend this mana only to cast a legendary spell,
    /// and that spell can't be countered."
    LegendarySpell,
    /// Sunken Citadel: "Spend this mana only to activate abilities of land
    /// sources."
    LandAbility,
    /// CR 106.6, 205.3m: "Spend this mana only to cast a creature spell of
    /// the chosen type". The printed ability names no type, and the mana it
    /// adds carries the type chosen as the land entered.
    CreatureOfChosenType {
        creature_type: Option<String>,
        rider: ChosenTypeRider,
    },
}

/// CR 106.6: what a creature-type restriction adds to "spend this mana only
/// to cast a creature spell of the chosen type".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChosenTypeRider {
    None,
    CantBeCountered,
    OrCreatureAbility,
}

/// CR 106.6: what mana is spent on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpendPurpose {
    /// A cost that no restriction names.
    Other,
    Spell {
        is_creature: bool,
        is_colorless_eldrazi: bool,
        is_legendary: bool,
        /// CR 205.3m: the creature types of a creature spell.
        creature_types: Vec<String>,
    },
    Ability {
        of_colorless_eldrazi: bool,
        of_land: bool,
        /// CR 205.3m: the creature types of a creature source.
        creature_types: Vec<String>,
    },
}

impl ManaRestriction {
    /// Whether mana with this restriction can pay for `purpose`.
    pub fn allows(&self, purpose: &SpendPurpose) -> bool {
        match self {
            Self::HasteForCreatureSpell => true,
            _ => self.is_meant_for(purpose),
        }
    }

    /// CR 106.6: whether the mana gives haste to what it pays for.
    pub fn grants_haste(&self, purpose: &SpendPurpose) -> bool {
        *self == Self::HasteForCreatureSpell && self.is_meant_for(purpose)
    }

    /// CR 106.6: whether the mana stops what it pays for from being
    /// countered.
    pub fn makes_uncounterable(&self, purpose: &SpendPurpose) -> bool {
        let uncounterable = matches!(
            self,
            Self::LegendarySpell
                | Self::CreatureOfChosenType {
                    rider: ChosenTypeRider::CantBeCountered,
                    ..
                }
        );
        uncounterable && self.is_meant_for(purpose)
    }

    /// Whether `purpose` is what the restriction names. Such mana is spent
    /// before unrestricted mana, which can pay for more.
    fn is_meant_for(&self, purpose: &SpendPurpose) -> bool {
        match (self, purpose) {
            (
                Self::CreatureSpell | Self::HasteForCreatureSpell,
                SpendPurpose::Spell { is_creature, .. },
            ) => *is_creature,
            (
                Self::EldraziSpellOrAbility,
                SpendPurpose::Spell {
                    is_colorless_eldrazi: is_eldrazi,
                    ..
                }
                | SpendPurpose::Ability {
                    of_colorless_eldrazi: is_eldrazi,
                    ..
                },
            ) => *is_eldrazi,
            (Self::LandAbility, SpendPurpose::Ability { of_land, .. }) => *of_land,
            (Self::LegendarySpell, SpendPurpose::Spell { is_legendary, .. }) => *is_legendary,
            (
                Self::CreatureOfChosenType {
                    creature_type: Some(chosen),
                    ..
                },
                SpendPurpose::Spell {
                    is_creature: true,
                    creature_types,
                    ..
                },
            )
            | (
                Self::CreatureOfChosenType {
                    creature_type: Some(chosen),
                    rider: ChosenTypeRider::OrCreatureAbility,
                },
                SpendPurpose::Ability { creature_types, .. },
            ) => creature_types.contains(chosen),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_chosen_type;
#[cfg(test)]
mod tests_cost_colors;
#[cfg(test)]
mod tests_display;
#[cfg(test)]
mod tests_legendary;
#[cfg(test)]
mod tests_pool_empty;
#[cfg(test)]
mod tests_purpose;
