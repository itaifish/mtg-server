use super::{
    and_list, capitalized, lower_words, number_word, or_list, uncapitalized, with_article,
};

const BEYOND_THE_WORDS: u32 = 11;

fn items(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

#[test]
fn a_variant_name_is_split_into_lowercase_words() {
    assert_eq!(lower_words("FirstStrike"), "first strike");
    assert_eq!(lower_words("Stun"), "stun");
}

#[test]
fn a_sentence_takes_and_loses_its_capital() {
    assert_eq!(capitalized("draw a card"), "Draw a card");
    assert_eq!(uncapitalized("Draw a card"), "draw a card");
}

#[test]
fn a_symbol_or_x_keeps_its_case_after_other_words() {
    assert_eq!(uncapitalized("X damage"), "X damage");
    assert_eq!(uncapitalized("{T}: Add {G}"), "{T}: Add {G}");
}

#[test]
fn the_article_agrees_with_the_noun() {
    assert_eq!(with_article("creature"), "a creature");
    assert_eq!(with_article("oil counter"), "an oil counter");
}

#[test]
fn a_small_number_is_a_word_and_a_large_one_is_digits() {
    assert_eq!(number_word(2), "two");
    assert_eq!(number_word(BEYOND_THE_WORDS), "11");
}

#[test]
fn a_list_ends_with_its_conjunction() {
    assert_eq!(or_list(&items(&["Swamp", "Forest"])), "Swamp or Forest");
    assert_eq!(
        and_list(&items(&["artifact", "creature", "land"])),
        "artifact, creature and land"
    );
    assert_eq!(or_list(&items(&["land"])), "land");
}
