//! CR 601.2c, 115.1, 702.47b: a spell with a spliced card asks for its
//! targets one at a time, and offers each target that fits the targets
//! chosen before it.

use super::super::targets::tests_relation_support::{
    add_red, damage, damage_to_related_targets, object, offered, player, red_cost, red_in_pool,
    stack_targets, three_player_game, CAROL, SIZE,
};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::{
    assert_illegal, creature, free_spell, in_hand, on_battlefield, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, resolve_choice, ActionError};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{CastRequest, CastingRules, Splice};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

const ARCANE: &str = "Arcane";
/// {R} for the spell and {R} for the splice cost.
const SPELL_WITH_SPLICE: u32 = 2;
const SPLICED_TARGET: usize = 0;

/// An Arcane instant: "deals 1 damage to target player and 1 damage to
/// target creature that player controls."
fn arcane_with_related_targets() -> CardDefinition {
    CardDefinition {
        mana_cost: Some(red_cost()),
        subtypes: vec![ARCANE.into()],
        ..free_spell(
            CardType::Instant,
            damage_to_related_targets(TargetKind::Player),
        )
    }
}

/// "Deals 1 damage to target creature. Splice onto Arcane {R}."
fn splice_card() -> CardDefinition {
    CardDefinition {
        mana_cost: Some(red_cost()),
        casting: CastingRules {
            splice: Some(Splice {
                onto_subtype: ARCANE.into(),
                cost: red_cost(),
            }),
            ..Default::default()
        },
        ..free_spell(
            CardType::Instant,
            damage(SPLICED_TARGET, vec![TargetKind::Creature]),
        )
    }
}

struct Cast {
    spell: ObjectId,
    bobs: ObjectId,
    carols: ObjectId,
}

/// Alice casts the Arcane spell with the other card spliced onto it and
/// the targets in `targets`. Bob and Carol each control a creature.
fn cast_with_splice(state: &mut GameState, targets: Option<Vec<SpellTarget>>) -> Cast {
    let bobs = on_battlefield(state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(state, CAROL, creature(SIZE, SIZE));
    let spell = in_hand(state, ALICE, arcane_with_related_targets());
    let spliced = in_hand(state, ALICE, splice_card());
    add_red(state, SPELL_WITH_SPLICE);
    let request = CastRequest {
        object_id: spell,
        spliced: Some(vec![spliced]),
        targets,
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
    Cast {
        spell,
        bobs,
        carols,
    }
}

fn answer(state: &mut GameState, target: SpellTarget) -> Result<(), ActionError> {
    resolve_choice(state, ALICE, DecisionAnswer::Objects(vec![target]))
}

#[test]
fn the_first_target_is_offered_when_the_related_target_has_a_choice() {
    let mut state = three_player_game();

    cast_with_splice(&mut state, None);

    assert_eq!(offered(&state), vec![player(BOB), player(CAROL)]);
}

#[test]
fn the_related_target_is_offered_for_the_target_chosen_before_it() {
    let mut state = three_player_game();
    let cast = cast_with_splice(&mut state, None);

    answer(&mut state, player(CAROL)).unwrap();

    assert_eq!(offered(&state), vec![object(cast.carols)]);
}

#[test]
fn the_related_target_is_offered_for_the_target_that_came_with_the_cast() {
    let mut state = three_player_game();

    let cast = cast_with_splice(&mut state, Some(vec![player(BOB)]));

    assert_eq!(offered(&state), vec![object(cast.bobs)]);
}

#[test]
fn a_related_target_of_another_player_is_refused_and_asked_for_again() {
    let mut state = three_player_game();
    let cast = cast_with_splice(&mut state, None);
    answer(&mut state, player(BOB)).unwrap();
    let waiting = serde_json::to_value(&state).unwrap();

    let refused = answer(&mut state, object(cast.carols));

    assert_illegal(refused, ILLEGAL_TARGET);
    assert_eq!(serde_json::to_value(&state).unwrap(), waiting);
    assert_eq!(red_in_pool(&state), SPELL_WITH_SPLICE);
    assert!(state.player_zones[ALICE].hand.contains(&cast.spell));
}

// CR 115.3: the spliced card uses the word "target" again, so the creature
// that is the spell's target is a choice for it.
#[test]
fn the_spliced_target_is_asked_last_and_the_spell_is_cast_with_all_three() {
    let mut state = three_player_game();
    let cast = cast_with_splice(&mut state, None);
    answer(&mut state, player(BOB)).unwrap();
    answer(&mut state, object(cast.bobs)).unwrap();

    assert_eq!(
        offered(&state),
        vec![object(cast.bobs), object(cast.carols)]
    );
    answer(&mut state, object(cast.bobs)).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(
        stack_targets(&state),
        vec![player(BOB), object(cast.bobs), object(cast.bobs)]
    );
    assert_eq!(red_in_pool(&state), 0);
}
