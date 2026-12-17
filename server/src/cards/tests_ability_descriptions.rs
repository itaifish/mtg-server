use super::registry::all_cards;
use crate::engine::actions::activate::ability_description;

/// The client shows the part of a description after the last separator as
/// the effect. A single name such as "DrawCards" is split into words.
const EFFECT_SEPARATOR: &str = ": ";

/// Text that shows an internal name or an unfilled template instead of
/// what the ability does, checked in lower case after the client splits
/// names into words. "ForTargetController" reads "for target controller".
const PLACEHOLDER_PATTERNS: [&str; 16] = [
    "for target controller",
    "as player",
    "set controller",
    "continuous",
    "custom",
    "extended",
    "placeholder",
    "unknown",
    "todo",
    "source counters",
    "imprinted",
    "{card}",
    "{owner}",
    "{controller}",
    "::",
    "{ ",
];

/// Effect names that read as plain English once split into words. The
/// client leaves "Sequence" out and shows only the costs.
const READABLE_NAMES: [&str; 17] = [
    "AddCounters",
    "AddMana",
    "Adapt",
    "Attach",
    "Bounce",
    "CreateToken",
    "DealDamage",
    "Discard",
    "DrawCards",
    "Earthbend",
    "GainLife",
    "Ninjutsu",
    "Proliferate",
    "Regenerate",
    "SearchLibrary",
    "Sequence",
    "Suspend",
];

/// "ForTargetController" becomes "for target controller".
fn as_words(effect: &str) -> String {
    let mut text = String::new();
    for (index, character) in effect.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            text.push(' ');
        }
        text.extend(character.to_lowercase());
    }
    text
}

/// The card name and the effect part of every activated ability's
/// description, in every zone.
fn effects() -> Vec<(String, String)> {
    let mut found = vec![];
    for card in all_cards() {
        for abilities in card.abilities.activated.values() {
            for ability in abilities {
                let description = ability_description(ability);
                let effect = description
                    .rsplit(EFFECT_SEPARATOR)
                    .next()
                    .unwrap_or_default()
                    .to_string();
                found.push((card.name.clone(), effect));
            }
        }
    }
    found
}

#[test]
fn no_ability_description_has_placeholder_phrasing() {
    let found: Vec<String> = effects()
        .into_iter()
        .filter(|(_, effect)| {
            let text = as_words(effect);
            PLACEHOLDER_PATTERNS
                .iter()
                .any(|pattern| text.contains(pattern))
        })
        .map(|(card, effect)| format!("{card}: {effect}"))
        .collect();

    assert!(found.is_empty(), "placeholder descriptions: {found:?}");
}

#[test]
fn an_effect_shown_by_its_name_has_a_name_that_reads_as_english() {
    let found: Vec<String> = effects()
        .into_iter()
        .filter(|(_, effect)| !effect.contains(' ') && !READABLE_NAMES.contains(&effect.as_str()))
        .map(|(card, effect)| format!("{card}: {effect}"))
        .collect();

    assert!(
        found.is_empty(),
        "add a label in effect_label.rs: {found:?}"
    );
}

#[test]
fn boseiju_names_what_its_channel_ability_does() {
    let boseiju: Vec<String> = effects()
        .into_iter()
        .filter(|(card, _)| card == "Boseiju, Who Endures")
        .map(|(_, effect)| effect)
        .collect();

    assert!(boseiju
        .contains(&"Destroy the target, then its controller searches their library".to_string()));
}
