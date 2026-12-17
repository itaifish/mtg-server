use super::{for_player, LegalAction};
use crate::engine::actions::pass_priority;
use crate::engine::actions::tests_support::{
    chosen, creature, free_spell, in_hand, land, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::game::ability::{AbilityCost, ActivatedAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::{Effect, TargetKind};
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const FIRST_ABILITY: usize = 0;

fn tap_target_creature() -> Effect {
    Effect::Tap {
        target: chosen(0, TargetKind::Creature),
    }
}

fn red_source() -> CardDefinition {
    let mut definition = land();
    definition.abilities.activated.insert(
        ZoneType::Battlefield,
        vec![ActivatedAbility::tap_for(ManaType::Red)],
    );
    definition
}

fn offers_cast(state: &GameState, player_id: &str, object_id: ObjectId) -> bool {
    for_player(state, player_id).iter().any(
        |action| matches!(action, LegalAction::CastSpell { object_id: id, .. } if *id == object_id),
    )
}

#[test]
fn a_land_is_offered_only_in_the_turn_of_its_player() {
    let mut state = main_phase_game();
    let her_land = in_hand(&mut state, ALICE, land());
    let his_land = in_hand(&mut state, BOB, land());
    assert!(for_player(&state, ALICE).contains(&LegalAction::PlayLand {
        object_id: her_land
    }));

    pass_priority(&mut state, ALICE).unwrap();

    assert!(!for_player(&state, BOB).contains(&LegalAction::PlayLand {
        object_id: his_land
    }));
}

#[test]
fn a_creature_spell_is_offered_only_in_the_turn_of_its_player() {
    let mut state = main_phase_game();
    let his_creature = in_hand(&mut state, BOB, creature(1, 1));
    let his_instant = in_hand(
        &mut state,
        BOB,
        free_spell(CardType::Instant, tap_target_creature()),
    );
    on_battlefield(&mut state, ALICE, creature(1, 1));

    pass_priority(&mut state, ALICE).unwrap();

    assert!(!offers_cast(&state, BOB, his_creature));
    assert!(offers_cast(&state, BOB, his_instant));
}

#[test]
fn a_spell_with_no_legal_target_is_not_offered() {
    let mut state = main_phase_game();
    let spell = in_hand(
        &mut state,
        ALICE,
        free_spell(CardType::Instant, tap_target_creature()),
    );
    assert!(!offers_cast(&state, ALICE, spell));

    on_battlefield(&mut state, BOB, creature(1, 1));

    assert!(offers_cast(&state, ALICE, spell));
}

#[test]
fn a_mana_ability_is_offered_while_its_cost_can_be_paid() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, red_source());
    let action = LegalAction::ActivateManaAbility {
        object_id: source,
        ability_index: FIRST_ABILITY,
        mana_produced: vec![ManaProduction::new(ManaType::Red, 1)],
        costs: vec![AbilityCost::TapSelf],
        sacrifice_candidates: vec![],
    };
    assert!(for_player(&state, ALICE).contains(&action));

    state.objects.get_mut(&source).unwrap().tapped = true;

    assert!(!for_player(&state, ALICE).contains(&action));
}
