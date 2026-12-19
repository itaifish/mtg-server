/// How the bot plays and what the decks hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Style {
    /// The frozen lists, and the bot without the extended or purposeful choices.
    Classic,
    /// Half of the seats swap in sideboard cards and half hold guest cards. The bot
    /// also reveals cards from the opening hand and takes a card with most wishes.
    Extended,
    /// The extended decks, and a bot that plays toward a win. `soak/bot.rs` holds the rules.
    #[default]
    Purposeful,
}

/// The name of each style in `MTG_SOAK_STYLE`.
#[cfg(test)]
const STYLE_NAMES: [(&str, Style); 3] = [
    ("classic", Style::Classic),
    ("extended", Style::Extended),
    ("purposeful", Style::Purposeful),
];
/// The name of `Styles::Mixed` in `MTG_SOAK_STYLE`.
#[cfg(test)]
const MIXED_NAME: &str = "mixed";
/// In a mixed soak, one seed in this many plays the extended style.
pub(crate) const EXTENDED_SEED_PERIOD: u64 = 3;

/// The style of each seed of a soak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Styles {
    /// Every seed plays this style.
    Only(Style),
    /// Every third seed plays the extended style and the other seeds play
    /// the purposeful style. The purposeful bot seldom aims at its side,
    /// sweeps the board while it is ahead, sacrifices a permanent for an
    /// ability or pays an alternative cost, so the extended seeds keep
    /// those lines covered.
    #[default]
    Mixed,
}

impl Styles {
    #[cfg(test)]
    pub(crate) fn named(name: &str) -> Option<Self> {
        if name == MIXED_NAME {
            return Some(Styles::Mixed);
        }
        Style::named(name).map(Styles::Only)
    }

    pub(crate) fn of_seed(self, seed: u64) -> Style {
        match self {
            Styles::Only(style) => style,
            Styles::Mixed if seed.is_multiple_of(EXTENDED_SEED_PERIOD) => Style::Extended,
            Styles::Mixed => Style::Purposeful,
        }
    }
}

impl Style {
    #[cfg(test)]
    pub(crate) fn named(name: &str) -> Option<Self> {
        STYLE_NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, style)| *style)
    }

    /// Whether the decks and the bot have what the extended style added.
    pub(crate) fn is_extended(self) -> bool {
        matches!(self, Style::Extended | Style::Purposeful)
    }

    pub(crate) fn plays_to_win(self) -> bool {
        self == Style::Purposeful
    }
}
