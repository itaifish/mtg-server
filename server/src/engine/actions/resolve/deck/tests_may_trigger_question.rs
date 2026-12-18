use super::may_prompt;

const TALENT_TEXT: &str =
    "Whenever you cast a noncreature spell, you may discard a card. If you do, draw a card.";
const TALENT_QUESTION: &str = "Discard a card? If you do, draw a card.";
const ONE_SENTENCE: &str = "When this enters, you may draw a card.";
const ONE_QUESTION: &str = "Draw a card?";
const TWO_STATEMENTS: &str =
    "You won the flip. Exile Ral and return him to the battlefield transformed";
const TWO_STATEMENTS_QUESTION: &str =
    "You won the flip. Exile Ral and return him to the battlefield transformed?";
const STATEMENT_WITH_STOP: &str = "Draw a card.";

#[test]
fn a_trigger_text_asks_what_follows_you_may_and_keeps_the_rest() {
    assert_eq!(may_prompt(TALENT_TEXT), TALENT_QUESTION);
}

#[test]
fn a_trigger_text_of_one_sentence_asks_the_choice_alone() {
    assert_eq!(may_prompt(ONE_SENTENCE), ONE_QUESTION);
}

#[test]
fn a_description_without_you_may_is_asked_whole() {
    assert_eq!(may_prompt(TWO_STATEMENTS), TWO_STATEMENTS_QUESTION);
}

#[test]
fn a_description_with_a_full_stop_ends_in_a_question_mark_alone() {
    assert_eq!(may_prompt(STATEMENT_WITH_STOP), ONE_QUESTION);
}
