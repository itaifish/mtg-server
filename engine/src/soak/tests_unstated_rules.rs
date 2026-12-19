use super::decisions::breaks_unstated_rule;
use crate::engine::actions::ActionError;
use crate::game::state::TRAMPLE_NEEDS_LETHAL_DAMAGE;

const OTHER_REFUSAL: &str = "the answer does not fit the choice of the spell being cast";

// CR 702.19b: a random division of trample damage can skip lethal damage on
// a blocker. The soak listed that refusal as an engine anomaly.
#[test]
fn a_trample_division_without_lethal_damage_is_the_bots_mistake() {
    let error = ActionError::Illegal(TRAMPLE_NEEDS_LETHAL_DAMAGE.into());

    assert!(breaks_unstated_rule(&error));
}

#[test]
fn another_refusal_of_an_in_bounds_answer_is_still_an_anomaly() {
    assert!(!breaks_unstated_rule(&ActionError::Illegal(
        OTHER_REFUSAL.into()
    )));
}
