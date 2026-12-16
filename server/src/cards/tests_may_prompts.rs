use super::registry::registry_cards;

const DESCRIPTION_FIELD: &str = "description: \"";
const QUESTION_MARK: char = '?';

/// The text of every `description` field in the Debug form of `card`,
/// back face included.
fn descriptions(card_debug: &str) -> Vec<&str> {
    card_debug
        .match_indices(DESCRIPTION_FIELD)
        .filter_map(|(start, _)| {
            let text = &card_debug[start + DESCRIPTION_FIELD.len()..];
            text.find('"').map(|end| &text[..end])
        })
        .collect()
}

/// The engine asks a "may" choice with the description and a question mark
/// after it, so a description that ends in one shows the player "??".
#[test]
fn no_card_description_ends_in_a_question_mark() {
    let offenders: Vec<String> = registry_cards()
        .iter()
        .flat_map(|card| {
            let debug = format!("{card:?}");
            descriptions(&debug)
                .into_iter()
                .filter(|text| text.ends_with(QUESTION_MARK))
                .map(|text| format!("{}: {text}", card.name))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(offenders.is_empty(), "{offenders:#?}");
}

#[test]
fn descriptions_reads_each_field() {
    let debug = r#"May { description: "Draw?" } X { description: "Gain 1 life" }"#;
    assert_eq!(descriptions(debug), ["Draw?", "Gain 1 life"]);
}
