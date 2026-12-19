use std::collections::HashMap;

use super::{for_player, target_kinds_of, LegalAction, TargetRequirement};
use crate::engine::actions::tests_support::{
    creature, free_spell, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::game::ability::{Abilities, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::{Effect, TargetKind, TargetSpec, Value};
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

/// A red spell with one creature or planeswalker target.
const RED_REMOVAL: &str = "Galvanic Discharge";
/// Protection from black and from red.
const PROTECTED: &str = "Sanctifier en-Vec";
const DAMAGE: u32 = 1;
const FIRST_TARGET: usize = 0;

fn damage_to(valid_kinds: Vec<TargetKind>) -> Effect {
    Effect::DealDamage {
        amount: Value::Constant(DAMAGE),
        target: TargetSpec::Chosen {
            index: FIRST_TARGET,
            valid_kinds,
        },
    }
}

fn player(player_id: &str) -> SpellTarget {
    SpellTarget::Player(player_id.into())
}

fn cast_requirements(state: &GameState, spell: ObjectId) -> Vec<TargetRequirement> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                ..
            } if object_id == spell => Some(target_requirements),
            _ => None,
        })
        .unwrap_or_else(|| panic!("object {spell} has no cast action"))
}

fn ability_requirements(state: &GameState, source: ObjectId) -> Vec<TargetRequirement> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::ActivateAbility {
                object_id,
                target_requirements,
                ..
            } if object_id == source => Some(target_requirements),
            _ => None,
        })
        .unwrap_or_else(|| panic!("object {source} has no ability action"))
}

// CR 115.1: the players in turn order, then the permanents in object order.
#[test]
fn a_spell_lists_each_player_and_creature_it_can_target() {
    let mut state = main_phase_game();
    let kinds = vec![TargetKind::Player, TargetKind::Creature];
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, damage_to(kinds.clone())),
    );
    let mine = on_battlefield(&mut state, ALICE, creature(2, 2));
    let theirs = on_battlefield(&mut state, BOB, creature(2, 2));

    let requirements = cast_requirements(&state, spell);

    assert_eq!(target_kinds_of(&requirements), vec![kinds]);
    assert_eq!(
        requirements[0].legal_targets,
        vec![
            player(ALICE),
            player(BOB),
            SpellTarget::Object(mine),
            SpellTarget::Object(theirs)
        ]
    );
}

// CR 702.16b
#[test]
fn a_creature_with_protection_from_the_spell_is_not_a_listed_target() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, registered(RED_REMOVAL));
    on_battlefield(&mut state, BOB, registered(PROTECTED));
    let unprotected = on_battlefield(&mut state, BOB, creature(2, 2));

    let requirements = cast_requirements(&state, spell);

    assert_eq!(
        requirements[0].legal_targets,
        vec![SpellTarget::Object(unprotected)]
    );
}

#[test]
fn an_ability_lists_the_legal_targets_of_its_target() {
    let mut state = main_phase_game();
    let ability = ActivatedAbility::on_stack(vec![], damage_to(vec![TargetKind::Creature]));
    let source = on_battlefield(
        &mut state,
        ALICE,
        CardDefinition {
            abilities: Abilities {
                activated: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
                ..Default::default()
            },
            ..creature(1, 1)
        },
    );
    let theirs = on_battlefield(&mut state, BOB, creature(2, 2));

    let requirements = ability_requirements(&state, source);

    assert_eq!(
        requirements[0].legal_targets,
        vec![SpellTarget::Object(source), SpellTarget::Object(theirs)]
    );
}
