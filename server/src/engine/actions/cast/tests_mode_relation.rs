//! CR 601.2c, 115.1: a mode that asks for its targets offers the targets
//! that fit each other, and asks again for targets that don't.

use super::tests_relation_support::{
    add_red, damage_to_related_targets, object, offered, player, red_cost, red_in_pool,
    stack_targets, three_player_game, CAROL, SIZE,
};
use crate::engine::actions::legality::ILLEGAL_TARGET;
use crate::engine::actions::tests_support::{
    assert_illegal, creature, free_spell, in_hand, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::actions::{cast_spell_with, resolve_choice, ActionError};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::casting::{CastRequest, CastingRules, Mode, ModeEffect, Modes};
use crate::game::effect::{Effect, TargetKind};
use crate::game::stack::SpellTarget;
use crate::game::state::{DecisionAnswer, GameState};

const MODE_LABEL: &str = "Damage a player and a creature that player controls";
const PLANESWALKER: &str = "Liliana of the Veil";
const ONLY_MODE: u32 = 0;
const SPELL_COST: u32 = 1;

fn modal_spell(effect: Effect) -> CardDefinition {
    CardDefinition {
        mana_cost: Some(red_cost()),
        spell_effect: None,
        casting: CastingRules {
            modes: Some(Modes {
                min: 1,
                max: 1,
                options: vec![Mode {
                    label: MODE_LABEL.into(),
                    effect: ModeEffect::Fixed(effect),
                }],
            }),
            ..Default::default()
        },
        ..free_spell(CardType::Instant, Effect::Sequence(vec![]))
    }
}

/// Alice casts the spell with its one mode and no targets, so the mode
/// asks for them.
fn cast_for_asked_targets(
    state: &mut GameState,
    first: TargetKind,
) -> (ObjectId, Result<(), ActionError>) {
    let spell = in_hand(state, ALICE, modal_spell(damage_to_related_targets(first)));
    add_red(state, SPELL_COST);
    let request = CastRequest {
        object_id: spell,
        modes: Some(vec![ONLY_MODE]),
        ..Default::default()
    };
    (spell, cast_spell_with(state, ALICE, request))
}

fn answer(state: &mut GameState, targets: Vec<SpellTarget>) {
    resolve_choice(state, ALICE, DecisionAnswer::Objects(targets)).unwrap();
}

fn in_alices_hand(state: &GameState, spell: ObjectId) -> bool {
    state.player_zones[ALICE].hand.contains(&spell)
}

#[test]
fn a_mode_offers_only_targets_that_fit_a_related_target() {
    let mut state = three_player_game();
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(&mut state, CAROL, creature(SIZE, SIZE));

    cast_for_asked_targets(&mut state, TargetKind::Player)
        .1
        .unwrap();

    assert_eq!(
        offered(&state),
        vec![player(BOB), player(CAROL), object(bobs), object(carols)]
    );
}

#[test]
fn a_related_target_of_another_player_is_asked_for_again_and_nothing_is_paid() {
    let mut state = three_player_game();
    let bobs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let carols = on_battlefield(&mut state, CAROL, creature(SIZE, SIZE));
    let (spell, cast) = cast_for_asked_targets(&mut state, TargetKind::Player);
    cast.unwrap();
    let asked = serde_json::to_value(&state.pending_decision).unwrap();

    answer(&mut state, vec![player(BOB), object(carols)]);

    assert_eq!(
        serde_json::to_value(&state.pending_decision).unwrap(),
        asked
    );
    assert_eq!(red_in_pool(&state), SPELL_COST);
    assert!(in_alices_hand(&state, spell));
    assert!(state.stack.is_empty());

    answer(&mut state, vec![player(BOB), object(bobs)]);

    assert!(state.pending_decision.is_none());
    assert_eq!(stack_targets(&state), vec![player(BOB), object(bobs)]);
    assert_eq!(red_in_pool(&state), 0);
}

// CR 601.2c: Carol's planeswalker is the one first target and Bob's
// creature the one creature, and the two don't fit each other.
#[test]
fn a_mode_with_no_choice_of_related_targets_cannot_be_cast() {
    let mut state = three_player_game();
    on_battlefield(&mut state, CAROL, registered(PLANESWALKER));
    on_battlefield(&mut state, BOB, creature(SIZE, SIZE));

    let (spell, cast) = cast_for_asked_targets(&mut state, TargetKind::Planeswalker);

    assert_illegal(cast, ILLEGAL_TARGET);
    assert!(state.pending_decision.is_none());
    assert_eq!(red_in_pool(&state), SPELL_COST);
    assert!(in_alices_hand(&state, spell));
}
