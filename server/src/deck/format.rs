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

impl Format {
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
