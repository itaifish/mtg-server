use std::collections::HashMap;

use super::tests_support::{
    cast_and_resolve, chosen, creature, life, main_phase_game, object_targets, on_battlefield,
    ALICE, BOB,
};
use super::{check_state_and_triggers, resolve_choice};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, TargetKind, Value};
use crate::game::event::{EventModification, TriggerEvent};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};
use crate::game::zone::ZoneType;

const LIFE_GAINED: u32 = 3;
const HAND_OPTION: &str = "hand";
const EXILE_OPTION: &str = "exile";

/// An enchantment with "If a card would be put into a graveyard from
/// anywhere, put it into `instead` instead."
fn graveyard_redirect(state: &mut GameState, instead: ZoneType) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        filters: vec![],
        modification: EventModification::RedirectToZone(instead),
        is_self_replacement: false,
    };
    let definition = CardDefinition {
        name: "Test Enchantment".into(),
        card_types: vec![CardType::Enchantment],
        abilities: Abilities {
            static_abilities: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    };
    on_battlefield(state, ALICE, definition)
}

/// One effect exiles instead and one returns to the hand instead.
fn two_redirects(state: &mut GameState) {
    graveyard_redirect(state, ZoneType::Exile);
    graveyard_redirect(state, ZoneType::Hand);
}

/// The index of the pending option that names `zone`.
fn option(state: &GameState, zone: &str) -> DecisionAnswer {
    let decision = state.pending_decision.as_ref().expect("a pending decision");
    let DecisionKind::ChooseMode { options, .. } = &decision.kind else {
        panic!("not a choice of options: {:?}", decision.kind);
    };
    let index = options
        .iter()
        .position(|label| label.contains(zone))
        .expect("an option for the zone");
    DecisionAnswer::Modes(vec![u32::try_from(index).unwrap()])
}

fn deal_lethal_damage(state: &mut GameState, object_id: ObjectId) {
    let card = state.objects.get_mut(&object_id).unwrap();
    card.damage_marked = card.definition.toughness.unwrap().unsigned_abs();
}

#[test]
fn the_controller_of_a_dying_creature_chooses_the_replacement() {
    let mut state = main_phase_game();
    two_redirects(&mut state);
    let doomed = on_battlefield(&mut state, BOB, creature(2, 2));
    deal_lethal_damage(&mut state, doomed);

    check_state_and_triggers(&mut state);

    // CR 616.1: Bob controls the creature, so Bob chooses.
    let decision = state.pending_decision.as_ref().unwrap();
    assert_eq!(decision.player_id, BOB);
    assert!(state.battlefield.contains(&doomed));
    let answer = option(&state, HAND_OPTION);
    resolve_choice(&mut state, BOB, answer).unwrap();
    assert!(state.player_zones[BOB].hand.contains(&doomed));
    assert!(state.pending_decision.is_none());
}

#[test]
fn the_controller_chooses_for_a_creature_another_player_owns() {
    let mut state = main_phase_game();
    two_redirects(&mut state);
    let borrowed = on_battlefield(&mut state, BOB, creature(2, 2));
    state.objects.get_mut(&borrowed).unwrap().controller = Some(ALICE.into());
    deal_lethal_damage(&mut state, borrowed);

    check_state_and_triggers(&mut state);

    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, ALICE);
    let answer = option(&state, EXILE_OPTION);
    resolve_choice(&mut state, ALICE, answer).unwrap();
    assert!(state.exile.contains(&borrowed));
}

#[test]
fn creatures_that_die_at_once_are_each_asked_in_turn() {
    let mut state = main_phase_game();
    two_redirects(&mut state);
    let first = on_battlefield(&mut state, BOB, creature(2, 2));
    let second = on_battlefield(&mut state, BOB, creature(2, 2));
    deal_lethal_damage(&mut state, first);
    deal_lethal_damage(&mut state, second);

    check_state_and_triggers(&mut state);
    let answer = option(&state, HAND_OPTION);
    resolve_choice(&mut state, BOB, answer).unwrap();
    let answer = option(&state, EXILE_OPTION);
    resolve_choice(&mut state, BOB, answer).unwrap();

    assert!(state.player_zones[BOB].hand.contains(&first));
    assert!(state.exile.contains(&second));
    assert!(state.pending_decision.is_none());
}

#[test]
fn a_resolving_spell_waits_for_the_choice_and_then_finishes() {
    let mut state = main_phase_game();
    two_redirects(&mut state);
    let target = on_battlefield(&mut state, BOB, creature(2, 2));
    let life_before = life(&state, ALICE);
    let effect = Effect::Sequence(vec![
        Effect::Destroy {
            target: chosen(0, TargetKind::Creature),
        },
        Effect::GainLife {
            amount: Value::Constant(LIFE_GAINED),
            player: PlayerSpec::Controller,
        },
    ]);

    let spell = cast_and_resolve(&mut state, effect, object_targets(&[target])).unwrap();

    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, BOB);
    assert_eq!(
        life(&state, ALICE),
        life_before,
        "the rest of the spell waits"
    );
    let answer = option(&state, EXILE_OPTION);
    resolve_choice(&mut state, BOB, answer).unwrap();
    assert!(state.exile.contains(&target));
    assert_eq!(
        life(&state, ALICE),
        life_before + i32::try_from(LIFE_GAINED).unwrap()
    );

    // CR 608.2n: the spell then goes to the graveyard, and Alice, who
    // controls it, chooses how that is replaced.
    assert_eq!(state.pending_decision.as_ref().unwrap().player_id, ALICE);
    let answer = option(&state, HAND_OPTION);
    resolve_choice(&mut state, ALICE, answer).unwrap();
    assert!(state.player_zones[ALICE].hand.contains(&spell));
    assert!(state.stack.is_empty());
}

#[test]
fn an_option_outside_the_list_is_refused() {
    let mut state = main_phase_game();
    two_redirects(&mut state);
    let doomed = on_battlefield(&mut state, BOB, creature(2, 2));
    deal_lethal_damage(&mut state, doomed);
    check_state_and_triggers(&mut state);

    let past_the_end = DecisionAnswer::Modes(vec![u32::MAX]);

    assert!(resolve_choice(&mut state, BOB, past_the_end).is_err());
    assert!(state.pending_decision.is_some());
    assert!(state.battlefield.contains(&doomed));
}
