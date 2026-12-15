/// How the bot plays and what the decks hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Style {
    /// The frozen lists and the bot of the first soak. The regression seeds
    /// of that soak replay the same actions only with this style.
    Classic,
    /// Half of the seats swap sideboard cards into the deck and half hold
    /// the guest cards. The bot also reveals cards from the opening hand
    /// and takes a card with most wishes.
    Extended,
}
