const ONE: u32 = 1;
const NONE: u32 = 0;

/// The prompt of a decision that asks for between `min` and `max` targets.
pub(crate) fn target_count_prompt(min: u32, max: u32) -> String {
    match (min, max) {
        (ONE, ONE) => "Choose a target".to_string(),
        (NONE, ONE) => "Choose up to one target".to_string(),
        (NONE, _) => format!("Choose up to {max} targets"),
        _ if min == max => format!("Choose {max} targets"),
        _ => format!("Choose {min} to {max} targets"),
    }
}
