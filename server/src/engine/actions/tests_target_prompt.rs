use super::target_prompt::target_count_prompt;

#[test]
fn target_prompts_say_how_many_targets_in_words() {
    let cases = [
        ((1, 1), "Choose a target"),
        ((0, 1), "Choose up to one target"),
        ((0, 3), "Choose up to 3 targets"),
        ((2, 2), "Choose 2 targets"),
        ((1, 3), "Choose 1 to 3 targets"),
    ];
    for ((min, max), expected) in cases {
        assert_eq!(target_count_prompt(min, max), expected);
    }
}
