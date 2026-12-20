use super::module_words::{module_within, word_parts};

const NAMES: [&str; 3] = ["Reanimator", "LivingEnd", "Control"];

#[test]
fn a_word_splits_at_case_changes_digits_and_separators() {
    assert_eq!(word_parts("GainControl_2"), ["gain", "control", "2"]);
    assert_eq!(word_parts("=LivingEnd"), ["living", "end"]);
    assert_eq!(word_parts("reanimator-persist"), ["reanimator", "persist"]);
}

#[test]
fn a_module_name_is_found_as_a_whole_word() {
    assert_eq!(module_within("=Reanimator", NAMES), Some("Reanimator"));
}

#[test]
fn a_module_name_is_found_as_a_word_part_in_any_case() {
    for word in [
        "ReanimatorPersist",
        "=PersistReanimator",
        "reanimator_persist",
    ] {
        assert_eq!(module_within(word, NAMES), Some("Reanimator"), "{word}");
    }
    assert_eq!(
        module_within("SpellLivingEndCopy", NAMES),
        Some("LivingEnd")
    );
}

#[test]
fn a_module_name_inside_a_longer_word_part_is_not_found() {
    for word in ["Reanimated", "Controller", "=LivingEnder", "Living"] {
        assert_eq!(module_within(word, NAMES), None, "{word}");
    }
}
