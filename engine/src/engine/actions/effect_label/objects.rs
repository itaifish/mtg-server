use crate::game::effect::{LibraryFilter, TokenDefinition};
use crate::game::text::{and_list, or_list};
use crate::game::zone::ZoneType;

use super::keyword_text;
use super::nouns::{card_type_name, color_name};

const COLORLESS: &str = "colorless";
const CARD: &str = "card";
const CARDS: &str = "cards";
const NO_MANA_VALUE: u32 = 0;

/// "2/1 white Cat Warrior creature token" or "Food token", with "tokens"
/// when `plural` is set.
pub(super) fn token_noun(token: &TokenDefinition, plural: bool) -> String {
    let ending = if plural { "tokens" } else { "token" };
    let (Some(power), Some(toughness)) = (token.power, token.toughness) else {
        return format!("{} {ending}", token.name);
    };
    let colors: Vec<String> = token.colors.iter().copied().map(color_name).collect();
    let color = if colors.is_empty() {
        COLORLESS.to_string()
    } else {
        and_list(&colors)
    };
    let mut words = vec![format!("{power}/{toughness}"), color];
    words.extend(token.subtypes.iter().cloned());
    words.extend(token.card_types.iter().copied().map(card_type_name));
    words.push(ending.to_string());
    let keywords: Vec<String> = token.keywords.keys().map(keyword_text).collect();
    if keywords.is_empty() {
        words.join(" ")
    } else {
        format!("{} with {}", words.join(" "), and_list(&keywords))
    }
}

/// "Swamp or Forest card", "basic land card" or "card with mana value 0",
/// with "cards" when `plural` is set.
pub(super) fn library_card_noun(filter: &LibraryFilter, plural: bool) -> String {
    let card = if plural { CARDS } else { CARD };
    if let Some(name) = &filter.name {
        return format!("{card} named {name}");
    }
    let mut words: Vec<String> = vec![];
    if filter.basic {
        words.push("basic".into());
    }
    if filter.colorless {
        words.push(COLORLESS.into());
    }
    if !filter.colors.is_empty() {
        let colors: Vec<String> = filter.colors.iter().copied().map(color_name).collect();
        words.push(or_list(&colors));
    }
    words.extend(
        filter
            .not_subtypes
            .iter()
            .map(|subtype| format!("non-{subtype}")),
    );
    words.extend(
        filter
            .not_card_types
            .iter()
            .map(|card_type| format!("non{}", card_type_name(*card_type))),
    );
    words.extend(filter.all_subtypes.iter().cloned());
    if !filter.any_subtypes.is_empty() {
        words.push(or_list(&filter.any_subtypes));
    } else if filter.all_subtypes.is_empty() && !filter.card_types.is_empty() {
        let types: Vec<String> = filter
            .card_types
            .iter()
            .copied()
            .map(card_type_name)
            .collect();
        words.push(or_list(&types));
    }
    words.push(card.to_string());
    format!("{}{}", words.join(" "), mana_text(filter))
}

fn mana_text(filter: &LibraryFilter) -> String {
    if !filter.mana_cost_in.is_empty() {
        let costs: Vec<String> = filter
            .mana_cost_in
            .iter()
            .map(ToString::to_string)
            .collect();
        return format!(" with mana cost {}", or_list(&costs));
    }
    match (filter.mana_value_at_least, filter.mana_value_at_most) {
        (None, None) => String::new(),
        (None, Some(NO_MANA_VALUE)) => format!(" with mana value {NO_MANA_VALUE}"),
        (None, Some(most)) => format!(" with mana value {most} or less"),
        (Some(least), None) => format!(" with mana value {least} or greater"),
        (Some(least), Some(most)) if least == most => format!(" with mana value {least}"),
        (Some(least), Some(most)) => format!(" with mana value from {least} to {most}"),
    }
}

/// Where a search puts what it finds: "put it onto the battlefield
/// tapped" or "reveal them, put them into your hand". `None` for a zone
/// that no search here puts cards in.
pub(super) fn placement(
    destination: ZoneType,
    reveal: bool,
    tapped: bool,
    plural: bool,
) -> Option<String> {
    let it = if plural { "them" } else { "it" };
    let put = match destination {
        ZoneType::Battlefield if tapped => format!("put {it} onto the battlefield tapped"),
        ZoneType::Battlefield => format!("put {it} onto the battlefield"),
        ZoneType::Hand => format!("put {it} into your hand"),
        ZoneType::Graveyard => format!("put {it} into your graveyard"),
        ZoneType::Exile => format!("exile {it}"),
        _ => return None,
    };
    Some(if reveal {
        format!("reveal {it}, {put}")
    } else {
        put
    })
}
