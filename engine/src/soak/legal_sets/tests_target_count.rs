use super::super::{Mismatch, Tally};
use super::ability;
use crate::engine::actions::tests_support::{main_phase_game, on_battlefield, registered, ALICE};
use crate::engine::legal_actions::{for_player, LegalAction, TargetRequirement};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::state::GameState;

const RAL: &str = "Ral, Monsoon Mage";
const RAL_LOYALTY: u32 = 2;
/// CR 601.2c: Ral's -2 is "among one or two targets".
const RAL_FEWEST: usize = 1;
const RAL_MOST: usize = 2;

struct Listed {
    object_id: ObjectId,
    ability_index: usize,
    requirements: Vec<TargetRequirement>,
    fewest: Option<usize>,
    costs: Vec<AbilityCost>,
}

/// Ral, Leyline Prodigy on Alice's battlefield, and its listed -2.
fn ral_minus_two(state: &mut GameState) -> Listed {
    let ral = on_battlefield(state, ALICE, registered(RAL));
    let card = state.objects.get_mut(&ral).unwrap();
    card.transform();
    card.loyalty_counters = RAL_LOYALTY;
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                ability_index,
                target_requirements,
                fewest_targets,
                costs,
                ..
            } if object_id == ral && target_requirements.len() == RAL_MOST => Some(Listed {
                object_id,
                ability_index,
                requirements: target_requirements,
                fewest: fewest_targets,
                costs,
            }),
            _ => None,
        })
        .unwrap()
}

fn mismatches(state: &GameState, listed: &Listed, fewest: Option<usize>) -> Vec<Mismatch> {
    let checked = ability(
        state,
        ALICE,
        (listed.object_id, listed.ability_index),
        (&listed.requirements, fewest),
        &listed.costs,
        &[],
    );
    let mut tally = Tally::default();
    let found = checked.check_count(&mut tally);
    assert_eq!(tally.target_counts, 1);
    found
        .into_iter()
        .map(|disagreement| disagreement.mismatch)
        .collect()
}

#[test]
fn ral_minus_two_takes_its_listed_fewest_and_refuses_none() {
    let mut state = main_phase_game();
    let listed = ral_minus_two(&mut state);

    assert_eq!(listed.fewest, Some(RAL_FEWEST));
    assert_eq!(mismatches(&state, &listed, listed.fewest), vec![]);
}

#[test]
fn a_fewest_below_what_the_engine_takes_is_refused() {
    let mut state = main_phase_game();
    let listed = ral_minus_two(&mut state);

    assert_eq!(
        mismatches(&state, &listed, Some(0)),
        vec![Mismatch::FewestTargetsRefused]
    );
}

#[test]
fn a_list_that_needs_every_target_finds_one_fewer_accepted() {
    let mut state = main_phase_game();
    let listed = ral_minus_two(&mut state);

    assert_eq!(
        mismatches(&state, &listed, None),
        vec![Mismatch::FewerTargetsAccepted]
    );
}
