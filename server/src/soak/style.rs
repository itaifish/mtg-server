/// How the bot plays and what the decks hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum Style {
    /// The frozen lists and the bot of the first soak. The regression seeds
    /// of that soak replay the same actions only with this style.
    Classic,
    /// Half of the seats swap sideboard cards into the deck and half hold
    /// the guest cards. The bot also reveals cards from the opening hand
    /// and takes a card with most wishes. The regression seeds of the
    /// Affinity soak replay the same actions only with this style.
    Extended,
    /// The extended decks and bot, and the bot plays toward a win:
    /// - It attacks with every creature when the defending player has no
    ///   untapped creature.
    /// - It aims the targets of a triggered ability at the opponent's
    ///   side, and chooses no target when it can and the only legal
    ///   targets are permanents it controls.
    /// - It seldom casts a spell or activates an ability whose targets
    ///   are all permanents it controls, when the targets could be an
    ///   opponent's.
    /// - It seldom casts a spell that hits the creatures of every player
    ///   while it controls at least as many as the opponent.
    /// - It seldom activates an ability that sacrifices another permanent.
    /// - It pays the mana cost of a spell more often than an alternative
    ///   cost.
    #[default]
    Purposeful,
}

/// The name of each style in `MTG_SOAK_STYLE`.
const STYLE_NAMES: [(&str, Style); 3] = [
    ("classic", Style::Classic),
    ("extended", Style::Extended),
    ("purposeful", Style::Purposeful),
];

impl Style {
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
