use super::decisions::minimal_answer;
use super::matchup::SEATS;
use crate::game::stack::SpellTarget;
use crate::game::state::{Continuation, DecisionKind, PendingDecision};

const DAMAGE: u32 = 5;

/// CR 510.1c: five damage divided among two blockers and a player. The
/// first of each choice is three answers, which is not a division of five.
#[test]
fn a_division_with_fewer_choices_than_its_amount_has_no_minimal_answer() {
    let division = PendingDecision {
        player_id: SEATS[0].to_string(),
        kind: DecisionKind::ChooseObjects {
            min: DAMAGE,
            max: DAMAGE,
            legal: (1..=3).map(SpellTarget::Object).collect(),
            reveal_hidden: false,
            allow_repeats: true,
        },
        prompt: String::new(),
        continuation: Continuation::default(),
    };

    assert_eq!(minimal_answer(&division), None);
}
