use super::registry::all_cards;
use crate::engine::actions::activate::ability_description;

/// The client shows the part of a description after the last separator as
/// the effect.
const EFFECT_SEPARATOR: &str = ": ";

/// Text that shows an internal name or an unfilled template instead of
/// what the ability does, checked in lower case.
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
            let text = effect.to_lowercase();
            PLACEHOLDER_PATTERNS
                .iter()
                .any(|pattern| text.contains(pattern))
        })
        .map(|(card, effect)| format!("{card}: {effect}"))
        .collect();

    assert!(found.is_empty(), "placeholder descriptions: {found:?}");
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
