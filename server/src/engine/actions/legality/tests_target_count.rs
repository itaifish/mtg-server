use super::{
    check_target_count, fewest_ability_targets, fewest_effect_targets, VARIABLE_TARGET_COUNT,
};
use crate::engine::actions::tests_support::{assert_illegal, chosen, main_phase_game, ALICE, BOB};
use crate::game::ability::ActivatedAbility;
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::stack::SpellTarget;

const DAMAGE: u32 = 2;
const FEWEST: usize = 1;
const MOST: usize = 2;
const LOYALTY_CHANGE: i32 = -2;
const ONE_SLOT: usize = 1;

fn divided() -> Effect {
    ComboEffect::DividedDamageAmong {
        amount: DAMAGE,
        fewest: FEWEST,
        targets: (0..MOST)
            .map(|index| chosen(index, TargetKind::Player))
            .collect(),
    }
    .into()
}

fn gain_life() -> Effect {
    Effect::GainLife {
        amount: Value::Constant(DAMAGE),
        player: PlayerSpec::Controller,
    }
}

fn player_slots() -> Vec<Vec<TargetKind>> {
    vec![vec![TargetKind::Player]; MOST]
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.to_string())
}

#[test]
fn divided_damage_among_one_or_two_targets_takes_at_least_one() {
    assert_eq!(fewest_effect_targets(&divided(), MOST), Some(FEWEST));
}

#[test]
fn an_effect_that_needs_every_target_has_no_fewest() {
    assert_eq!(fewest_effect_targets(&gain_life(), ONE_SLOT), None);
}

#[test]
fn a_fewest_as_large_as_the_slots_is_no_fewest() {
    assert_eq!(fewest_effect_targets(&divided(), FEWEST), None);
}

#[test]
fn an_up_to_one_target_ability_takes_none() {
    let ability = ActivatedAbility::loyalty(LOYALTY_CHANGE, gain_life()).optional_target();

    assert_eq!(fewest_ability_targets(&ability, ONE_SLOT), Some(0));
}

#[test]
fn an_ability_without_targets_has_no_fewest() {
    let ability = ActivatedAbility::loyalty(LOYALTY_CHANGE, gain_life()).optional_target();

    assert_eq!(fewest_ability_targets(&ability, 0), None);
}

#[test]
fn a_divided_ability_takes_the_fewest_of_its_effect() {
    let ability = ActivatedAbility::loyalty(LOYALTY_CHANGE, divided());

    assert_eq!(fewest_ability_targets(&ability, MOST), Some(FEWEST));
}

#[test]
fn every_count_from_the_fewest_to_the_most_is_accepted() {
    let state = main_phase_game();
    let slots = player_slots();

    for targets in [vec![player(BOB)], vec![player(BOB), player(ALICE)]] {
        check_target_count(&state, ALICE, None, &slots, Some(FEWEST), &targets).unwrap();
    }
}

#[test]
fn fewer_than_the_fewest_more_than_the_most_or_a_repeat_is_refused() {
    let state = main_phase_game();
    let slots = player_slots();
    let refused = [
        vec![],
        vec![player(BOB), player(BOB)],
        vec![player(BOB), player(ALICE), player(BOB)],
    ];

    for targets in refused {
        assert_illegal(
            check_target_count(&state, ALICE, None, &slots, Some(FEWEST), &targets),
            VARIABLE_TARGET_COUNT,
        );
    }
}

#[test]
fn without_a_fewest_every_target_is_required() {
    let state = main_phase_game();
    let slots = player_slots();

    let result = check_target_count(&state, ALICE, None, &slots, None, &[player(BOB)]);

    assert!(result.is_err());
}
