use mtg_bot::cloning::signature::{signatures, Signature};
use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::DecisionAnswer;

const PLAYER: &str = "seat-1";
const SPELL: u64 = 40;
const LAND: u64 = 7;
const TARGET: u64 = 9;

fn cast(targets: Option<Vec<SpellTarget>>) -> GameAction {
    GameAction::CastSpell {
        request: Box::new(CastRequest {
            object_id: SPELL,
            targets,
            ..CastRequest::default()
        }),
        hold_priority: false,
    }
}

fn signature(action: GameAction) -> Signature {
    Signature::of(&action).expect("the action counts")
}

#[test]
fn mana_abilities_never_count() {
    let tap = GameAction::ActivateManaAbility {
        object_id: LAND,
        ability_index: 0,
        chosen_permanent: None,
        paying_for: None,
    };
    let log = [
        LoggedAction::new(PLAYER, tap),
        LoggedAction::new(PLAYER, cast(None)),
    ];
    assert_eq!(signatures(&log), vec![signature(cast(None))]);
}

#[test]
fn a_cast_matches_when_the_choices_both_sides_name_agree() {
    let open = signature(cast(None));
    let aimed = signature(cast(Some(vec![SpellTarget::Object(TARGET)])));
    let elsewhere = signature(cast(Some(vec![SpellTarget::Object(TARGET + 1)])));
    assert!(open.matches(&aimed));
    assert!(aimed.matches(&open));
    assert!(!aimed.matches(&elsewhere));
}

#[test]
fn chosen_objects_match_in_any_order() {
    let answer = |objects: [u64; 2]| {
        signature(GameAction::MakeChoice {
            answer: DecisionAnswer::Objects(objects.map(SpellTarget::Object).to_vec()),
        })
    };
    assert!(answer([1, 2]).matches(&answer([2, 1])));
    assert!(!answer([1, 2]).matches(&answer([1, 3])));
}

#[test]
fn other_actions_match_only_themselves() {
    assert!(signature(GameAction::PassPriority).matches(&signature(GameAction::PassPriority)));
    assert!(!signature(GameAction::PassPriority)
        .matches(&signature(GameAction::PlayLand { object_id: LAND })));
}
