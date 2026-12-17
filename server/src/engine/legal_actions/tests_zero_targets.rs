use super::{for_player, LegalAction, TargetRequirement};
use crate::engine::actions::tests_support::{
    chosen, free_spell, in_hand, main_phase_game, on_battlefield, pass_all, registered, ALICE,
};
use crate::engine::actions::{activate_ability, cast_spell};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::{Effect, TargetKind};
use crate::game::state::tests_helper::stack_library;
use crate::game::state::GameState;

const FORCE: &str = "Force of Vigor";
const TEFERI: &str = "Teferi, Time Raveler";
/// Teferi's -3 needs three loyalty counters.
const TEFERI_LOYALTY: u32 = 3;
/// CR 601.2c: "up to two target artifacts" and "up to one target".
const NO_TARGETS: usize = 0;
const TWO_TARGETS: usize = 2;
const DRAWN: &str = "Island";

fn has_no_legal_target(requirements: &[TargetRequirement]) -> bool {
    !requirements.is_empty()
        && requirements
            .iter()
            .all(|requirement| requirement.legal_targets.is_empty())
}

/// The target requirements and the fewest targets of the listed cast.
fn listed_cast(
    state: &GameState,
    spell: ObjectId,
) -> Option<(Vec<TargetRequirement>, Option<usize>)> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                fewest_targets,
                ..
            } if object_id == spell => Some((target_requirements, fewest_targets)),
            _ => None,
        })
}

/// A sorcery that destroys up to two target artifacts.
fn up_to_two_artifacts() -> Effect {
    RampEffect::UpToTargets {
        fewest: NO_TARGETS,
        effect: Box::new(Effect::Sequence(
            (0..TWO_TARGETS)
                .map(|index| Effect::Destroy {
                    target: chosen(index, TargetKind::Artifact),
                })
                .collect(),
        )),
    }
    .into()
}

#[test]
fn force_of_vigor_is_listed_with_no_artifact_or_enchantment() {
    let mut state = main_phase_game();
    let force = in_hand(&mut state, ALICE, registered(FORCE));

    let (requirements, fewest) = listed_cast(&state, force).unwrap();

    assert!(has_no_legal_target(&requirements));
    assert_eq!(fewest, Some(NO_TARGETS));
}

#[test]
fn an_up_to_two_targets_spell_is_listed_and_cast_with_none() {
    let mut state = main_phase_game();
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Sorcery, up_to_two_artifacts()),
    );

    assert!(listed_cast(&state, spell).is_some());
    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();
}

#[test]
fn a_spell_that_needs_a_target_with_no_legal_choice_is_not_listed() {
    let mut state = main_phase_game();
    let destroy_artifact = Effect::Destroy {
        target: chosen(0, TargetKind::Artifact),
    };
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Sorcery, destroy_artifact),
    );

    assert_eq!(listed_cast(&state, spell), None);
}

#[test]
fn an_up_to_one_target_ability_is_listed_and_activated_with_none() {
    let mut state = main_phase_game();
    let teferi = on_battlefield(&mut state, ALICE, registered(TEFERI));
    state.objects.get_mut(&teferi).unwrap().loyalty_counters = TEFERI_LOYALTY;

    let (ability_index, fewest) = for_player(&state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                fewest_targets,
                ..
            } if object_id == teferi && has_no_legal_target(&target_requirements) => {
                Some((ability_index, fewest_targets))
            }
            _ => None,
        })
        .unwrap();

    assert_eq!(fewest, Some(NO_TARGETS));
    let drawn = stack_library(&mut state, ALICE, &[DRAWN])[0];
    activate_ability(&mut state, ALICE, teferi, ability_index, vec![], &[]).unwrap();
    pass_all(&mut state).unwrap();

    // CR 115.1b: with no target chosen, the rest of the ability still
    // resolves: "Draw a card."
    assert!(state.stack.is_empty());
    assert!(state.player_zones[ALICE].hand.contains(&drawn));
}
