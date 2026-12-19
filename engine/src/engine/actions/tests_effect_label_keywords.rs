use super::effect_label::effect_label;
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::effect::extended::ExtendedEffect;
use crate::game::effect::{Effect, TargetSpec};
use crate::game::keyword::Keyword;

const WARD_COST: u32 = 2;
const FEWEST_BLOCKERS: u32 = 3;

fn until_end_of_turn(modification: Modification) -> Effect {
    ExtendedEffect::Continuous {
        target: TargetSpec::Source,
        layer: Layer::Ability,
        modification,
        duration: Duration::UntilEndOfTurn,
    }
    .into()
}

fn gives(keyword: Keyword) -> String {
    effect_label(&until_end_of_turn(Modification::AddKeyword(keyword)))
}

// CR 702.21a: ward is printed with its cost.
#[test]
fn ward_is_named_with_its_cost() {
    assert_eq!(
        gives(Keyword::Ward(WARD_COST)),
        "This permanent gains ward {2} until end of turn"
    );
}

// CR 702.16a: protection is printed "protection from [quality]".
#[test]
fn protection_is_named_with_its_quality() {
    assert_eq!(
        gives(Keyword::Protection("red".into())),
        "This permanent gains protection from red until end of turn"
    );
}

// CR 702.14a: landwalk is printed "[type]walk".
#[test]
fn landwalk_is_named_with_its_land_type() {
    assert_eq!(
        gives(Keyword::Landwalk("Swamp".into())),
        "This permanent gains swampwalk until end of turn"
    );
}

// CR 509.1b
#[test]
fn a_blocking_restriction_is_named_with_its_number_of_blockers() {
    assert_eq!(
        gives(Keyword::BlockedOnlyByAtLeast(FEWEST_BLOCKERS)),
        "This permanent gains \"can't be blocked except by 3 or more creatures\" until end of turn"
    );
}

#[test]
fn a_removed_keyword_with_a_cost_is_named_the_same_way() {
    let effect = until_end_of_turn(Modification::RemoveKeyword(Keyword::Ward(WARD_COST)));

    assert_eq!(
        effect_label(&effect),
        "This permanent loses ward {2} until end of turn"
    );
}

#[test]
fn a_keyword_of_two_words_keeps_its_plain_name() {
    assert_eq!(
        gives(Keyword::FirstStrike),
        "This permanent gains first strike until end of turn"
    );
}
