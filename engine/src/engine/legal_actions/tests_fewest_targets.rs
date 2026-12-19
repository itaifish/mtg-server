use super::{for_player, LegalAction};
use crate::engine::actions::cast_spell;
use crate::engine::actions::legality::VARIABLE_TARGET_COUNT;
use crate::engine::actions::tests_support::{
    assert_illegal, chosen, creature, free_spell, in_hand, main_phase_game, on_battlefield,
    registered, ALICE, BOB,
};
use crate::game::card::{CardType, ObjectId};
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const RAL: &str = "Ral, Monsoon Mage";
const TEFERI: &str = "Teferi, Time Raveler";
const LOYALTY: u32 = 3;
const DAMAGE: u32 = 2;
/// CR 601.2c: "among one or two targets".
const FEWEST: usize = 1;
const MOST: usize = 2;
/// CR 601.2c: "up to one target".
const NO_TARGETS: usize = 0;

fn planeswalker(state: &mut GameState, name: &str) -> ObjectId {
    let walker = on_battlefield(state, ALICE, registered(name));
    state.objects.get_mut(&walker).unwrap().loyalty_counters = LOYALTY;
    walker
}

/// The fewest targets of each listed ability of `source` that has targets.
fn ability_fewest(state: &GameState, source: ObjectId) -> Vec<Option<usize>> {
    for_player(state, ALICE)
        .into_iter()
        .filter_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                target_requirements,
                fewest_targets,
                ..
            } if object_id == source && !target_requirements.is_empty() => Some(fewest_targets),
            _ => None,
        })
        .collect()
}

fn cast_fewest(state: &GameState, spell: ObjectId) -> Option<Option<usize>> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                fewest_targets,
                ..
            } if object_id == spell => Some(fewest_targets),
            _ => None,
        })
}

fn divided_sorcery(state: &mut GameState) -> ObjectId {
    let effect = ComboEffect::DividedDamageAmong {
        amount: DAMAGE,
        fewest: FEWEST,
        targets: (0..MOST)
            .map(|index| chosen(index, TargetKind::Player))
            .collect(),
    }
    .into();
    in_hand(state, ALICE, free_spell(CardType::Sorcery, effect))
}

fn player(id: &str) -> SpellTarget {
    SpellTarget::Player(id.into())
}

#[test]
fn ral_minus_two_lists_one_as_its_fewest_targets() {
    let mut state = main_phase_game();
    let ral = planeswalker(&mut state, RAL);
    state.objects.get_mut(&ral).unwrap().transform();

    assert_eq!(ability_fewest(&state, ral), vec![Some(FEWEST)]);
}

#[test]
fn an_up_to_one_target_ability_lists_none_as_its_fewest_targets() {
    let mut state = main_phase_game();
    let teferi = planeswalker(&mut state, TEFERI);
    on_battlefield(&mut state, BOB, creature(2, 2));

    assert_eq!(ability_fewest(&state, teferi), vec![Some(NO_TARGETS)]);
}

#[test]
fn a_spell_that_needs_its_target_lists_no_fewest() {
    let mut state = main_phase_game();
    let bolt = in_hand(&mut state, ALICE, registered("Lightning Bolt"));

    assert_eq!(cast_fewest(&state, bolt), Some(None));
}

#[test]
fn a_spell_among_one_or_two_targets_is_cast_with_its_fewest() {
    let mut state = main_phase_game();
    let spell = divided_sorcery(&mut state);

    assert_eq!(cast_fewest(&state, spell), Some(Some(FEWEST)));
    cast_spell(&mut state, ALICE, spell, &[], vec![player(BOB)]).unwrap();
}

#[test]
fn a_spell_among_one_or_two_targets_is_refused_with_fewer() {
    let mut state = main_phase_game();
    let spell = divided_sorcery(&mut state);

    assert_illegal(
        cast_spell(&mut state, ALICE, spell, &[], vec![]),
        VARIABLE_TARGET_COUNT,
    );
}
