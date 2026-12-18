/// How the bot plays and what the decks hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub(crate) enum Style {
    /// The frozen lists and the bot of the first soak.
    Classic,
    /// Half of the seats swap sideboard cards into the deck and half hold
    /// the guest cards. The bot also reveals cards from the opening hand
    /// and takes a card with most wishes.
    Extended,
    /// The extended decks and bot, and the bot plays toward a win:
    /// - It attacks with every creature when the defending player has no
    ///   untapped creature.
    /// - It aims the targets of a triggered ability at the opponent's
    ///   side, and chooses no target when it can and the only legal
    ///   targets are permanents it controls.
    /// - It aims a target at a permanent that stops its creatures from
    ///   attacking, such as Ensnaring Bridge, when that permanent is legal.
    /// - It casts Ensnaring Bridge only when the Bridge stops more creature
    ///   power of the opponents than of its side.
    /// - It casts no spell while it has more creature power, one card fewer
    ///   in hand makes its Ensnaring Bridge stop one of its creatures, and
    ///   each creature of the opponent that the Bridge then stops has more
    ///   power. It still plays its lands, and it does not wait for a
    ///   creature with more power than its maximum hand size.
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
/// The name of `Styles::Mixed` in `MTG_SOAK_STYLE`.
const MIXED_NAME: &str = "mixed";
/// In a mixed soak, one seed in this many plays the extended style.
pub(crate) const EXTENDED_SEED_PERIOD: u64 = 3;

/// The style of each seed of a soak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Styles {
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
