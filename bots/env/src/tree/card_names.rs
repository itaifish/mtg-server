//! The candidates of a card name decision, bounded by `MAX_CANDIDATES`. The
//! engine offers every card name the game knows, which can outgrow the
//! candidate list. Such a decision becomes a choice of the next letter of the
//! name, repeated until the names that start with the chosen letters fit, and
//! then a choice of one of those names. A letter step offers one choice per
//! distinct next character, and card names use a few dozen characters, far
//! fewer than `MAX_CANDIDATES`.

/// One candidate of a `ChooseMode` decision: an option, or for a card name
/// decision the next letter of the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OptionChoice {
    /// The option at this index of the decision's options.
    Index(u32),
    /// The next character of the name.
    Letter(char),
}

/// The choices after `prefix`: each option that starts with `prefix` when
/// they number at most `limit`, else one `Letter` per next character, in
/// character order, with an option that equals `prefix` offered by name.
pub(crate) fn name_choices(options: &[String], prefix: &str, limit: usize) -> Vec<OptionChoice> {
    let matching: Vec<(u32, &str)> = options
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with(prefix))
        .filter_map(|(index, name)| Some((u32::try_from(index).ok()?, name.as_str())))
        .collect();
    if matching.len() <= limit {
        return matching
            .into_iter()
            .map(|(index, _)| OptionChoice::Index(index))
            .collect();
    }
    let mut letters: Vec<char> = matching
        .iter()
        .filter_map(|(_, name)| name[prefix.len()..].chars().next())
        .collect();
    letters.sort_unstable();
    letters.dedup();
    let whole = matching
        .iter()
        .filter(|(_, name)| name.len() == prefix.len())
        .map(|(index, _)| OptionChoice::Index(*index));
    whole
        .chain(letters.into_iter().map(OptionChoice::Letter))
        .collect()
}

#[cfg(test)]
#[path = "card_names_test.rs"]
mod tests;
