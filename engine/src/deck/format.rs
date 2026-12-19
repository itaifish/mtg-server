/// The format a game is played in. It decides which deck rules apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Standard,
    Modern,
    Legacy,
    Vintage,
    Commander,
    Pioneer,
    Pauper,
    Draft,
}

/// The text stored in the `games.format` column.
const STORED_NAMES: [(Format, &str); 8] = [
    (Format::Standard, "STANDARD"),
    (Format::Modern, "MODERN"),
    (Format::Legacy, "LEGACY"),
    (Format::Vintage, "VINTAGE"),
    (Format::Commander, "COMMANDER"),
    (Format::Pioneer, "PIONEER"),
    (Format::Pauper, "PAUPER"),
    (Format::Draft, "DRAFT"),
];

impl Format {
    pub fn stored_name(self) -> &'static str {
        STORED_NAMES
            .iter()
            .find_map(|(format, name)| (*format == self).then_some(*name))
            .expect("every format has a stored name")
    }

    pub fn from_stored_name(name: &str) -> Option<Self> {
        STORED_NAMES
            .iter()
            .find_map(|(format, stored)| (*stored == name).then_some(*format))
    }

    /// The name of the format in an error message for a player.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::Modern => "Modern",
            Self::Legacy => "Legacy",
            Self::Vintage => "Vintage",
            Self::Commander => "Commander",
            Self::Pioneer => "Pioneer",
            Self::Pauper => "Pauper",
            Self::Draft => "Draft",
        }
    }
}
