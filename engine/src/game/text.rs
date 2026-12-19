const VOWELS: &str = "aeiou";
const NUMBER_WORDS: [&str; 11] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

/// "FirstStrike" becomes "first strike".
pub fn lower_words(name: &str) -> String {
    let mut text = String::with_capacity(name.len() + 4);
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            text.push(' ');
        }
        text.extend(character.to_lowercase());
    }
    text
}

pub fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

/// "Draw a card" becomes "draw a card", to follow other words. A text
/// that starts with a number, a symbol or "X" stays as it is.
pub fn uncapitalized(text: &str) -> String {
    let mut characters = text.chars();
    let (Some(first), Some(second)) = (characters.next(), characters.next()) else {
        return text.to_string();
    };
    if !first.is_uppercase() || !second.is_lowercase() {
        return text.to_string();
    }
    first
        .to_lowercase()
        .chain([second])
        .chain(characters)
        .collect()
}

pub fn with_article(noun: &str) -> String {
    let starts_with_vowel = noun
        .chars()
        .next()
        .is_some_and(|first| VOWELS.contains(first.to_ascii_lowercase()));
    let article = if starts_with_vowel { "an" } else { "a" };
    format!("{article} {noun}")
}

/// "two" for 2. A number with no word here is written in digits.
pub fn number_word(number: u32) -> String {
    usize::try_from(number)
        .ok()
        .and_then(|index| NUMBER_WORDS.get(index))
        .map_or_else(|| number.to_string(), |word| (*word).to_string())
}

pub fn or_list(items: &[String]) -> String {
    joined(items, "or")
}

pub fn and_list(items: &[String]) -> String {
    joined(items, "and")
}

fn joined(items: &[String], conjunction: &str) -> String {
    match items {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} {conjunction} {last}", rest.join(", ")),
    }
}

#[cfg(test)]
mod tests;
