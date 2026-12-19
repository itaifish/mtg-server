use super::may_prompt;

const STATEMENT: &str = "Draw a card";
const QUESTION: &str = "Draw a card?";

#[test]
fn a_may_description_becomes_a_question() {
    assert_eq!(may_prompt(STATEMENT), QUESTION);
}

#[test]
fn a_may_description_that_is_a_question_keeps_one_question_mark() {
    assert_eq!(may_prompt(QUESTION), QUESTION);
}
