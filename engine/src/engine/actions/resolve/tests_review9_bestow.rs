use crate::engine::actions::tests_support::{main_phase_game, pass_all, ALICE};
use crate::engine::actions::{cast_spell_with, resolve_choice};
use crate::game::card::{CardType, ObjectId};
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::{add_creature, add_to_hand};
use crate::game::state::{DecisionAnswer, GameState};
use crate::game::zone::ZoneType;

const PHOENIX: &str = "Detective's Phoenix";
const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
/// Two cards with a total mana value of 6, for collect evidence 6.
const EVIDENCE: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];
const BESTOW_MANA: u32 = 1;

fn evidence(state: &mut GameState) -> Vec<SpellTarget> {
    EVIDENCE
        .iter()
        .map(|name| {
            let card = add_to_hand(state, name, ALICE);
            state.move_object(card, ZoneType::Graveyard);
            SpellTarget::Object(card)
        })
        .collect()
}

fn bestow_on(state: &mut GameState, creature: ObjectId) -> ObjectId {
    let phoenix = add_to_hand(state, PHOENIX, ALICE);
    let evidence = evidence(state);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Red, BESTOW_MANA);
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id: phoenix,
            targets: Some(vec![SpellTarget::Object(creature)]),
            way: Some(BESTOW_FROM_HAND),
            ..Default::default()
        },
    )
    .unwrap();
    resolve_choice(state, ALICE, DecisionAnswer::Objects(evidence)).unwrap();
    phoenix
}

fn resolve_all(state: &mut GameState) {
    while !state.stack.is_empty() && state.pending_decision.is_none() {
        pass_all(state).unwrap();
    }
}

fn is_creature(state: &GameState, object_id: ObjectId) -> bool {
    state
        .effective_card(object_id)
        .is_some_and(|card| card.card_types.contains(&CardType::Creature))
}

// CR 702.103e, 400.7
#[test]
fn a_bestowed_spell_becomes_a_creature_when_its_target_flickered_in_response() {
    let mut state = main_phase_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    let phoenix = bestow_on(&mut state, bear);

    state.move_object(bear, ZoneType::Exile);
    state.move_onto_battlefield(bear, &ALICE.to_string());
    resolve_all(&mut state);

    assert!(state.battlefield.contains(&phoenix));
    assert!(!state.objects[&phoenix].is_bestowed());
    assert!(state.objects[&phoenix].attached_to.is_none());
    assert!(is_creature(&state, phoenix));
}

#[test]
fn a_bestowed_spell_enchants_a_target_that_stayed() {
    let mut state = main_phase_game();
    let bear = add_creature(&mut state, ALICE, 2, 2);
    let phoenix = bestow_on(&mut state, bear);

    resolve_all(&mut state);

    assert!(state.objects[&phoenix].is_bestowed());
    assert_eq!(
        state.objects[&phoenix]
            .attached_to
            .map(|attached| attached.object_id),
        Some(bear)
    );
}
