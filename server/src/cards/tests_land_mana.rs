use super::tests_support::{
    add_mana, attack_bob, cast, game, in_hand, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::activate::MANA_ABILITY_ACTION;
use crate::engine::actions::cast::NOT_ENOUGH_MANA;
use crate::engine::actions::combat::{declare_attackers, ATTACKER_SUMMONING_SICK};
use crate::engine::actions::legality::INVALID_ABILITY_INDEX;
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{activate_ability, activate_mana_ability};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::ability::AbilityCost;
use crate::game::card::ObjectId;
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::{AttackTarget, AttackerInfo, GameState};

const TAP_FOR_MANA: usize = 0;
const SECOND_ABILITY: usize = 1;
const FETCH_ABILITY: usize = 0;
const ARENA_MANA: u32 = 2;

/// Alice has the two red mana of the exert ability of an Arena of Glory.
fn arena_mana(state: &mut GameState) -> ObjectId {
    let arena = permanent(state, ALICE, "Arena of Glory");
    add_mana(state, ALICE, ManaType::Red, 1);
    activate_mana_ability(state, ALICE, arena, SECOND_ABILITY).unwrap();
    arena
}

fn red_mana(state: &GameState) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(ManaType::Red)
}

fn cast_piker(state: &mut GameState) -> ObjectId {
    let piker = in_hand(state, ALICE, "Goblin Piker");
    cast(state, ALICE, piker, vec![]).unwrap();
    resolve(state);
    piker
}

fn cast_blood_moon(state: &mut GameState) {
    let moon = in_hand(state, ALICE, "Blood Moon");
    add_mana(state, ALICE, ManaType::Red, 3);
    cast(state, ALICE, moon, vec![]).unwrap();
    resolve(state);
}

#[test]
fn arena_of_glory_mana_gives_haste_to_a_creature_spell_until_end_of_turn() {
    let mut state = game();
    arena_mana(&mut state);
    assert_eq!(red_mana(&state), ARENA_MANA);

    let piker = cast_piker(&mut state);

    // CR 106.6, 400.7a
    assert!(state.objects[&piker].summoning_sick);
    assert!(state.has_effective_keyword(piker, &Keyword::Haste));
    attack_bob(&mut state, &[piker]);

    let battlefield = state.battlefield.clone();
    state.continuous_effects.cleanup_end_of_turn(&battlefield);
    assert!(!state.has_effective_keyword(piker, &Keyword::Haste));
}

#[test]
fn arena_of_glory_mana_spent_on_another_spell_gives_no_haste() {
    let mut state = game();
    arena_mana(&mut state);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();

    assert!(state.stack.contains(&bolt));
    assert_eq!(red_mana(&state), ARENA_MANA - 1);
}

#[test]
fn a_creature_spell_paid_with_other_mana_has_no_haste() {
    let mut state = game();
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    let piker = cast_piker(&mut state);

    assert!(!state.has_effective_keyword(piker, &Keyword::Haste));
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attackers = vec![AttackerInfo {
        object_id: piker,
        target: AttackTarget::Player(BOB.into()),
    }];
    assert_illegal(
        declare_attackers(&mut state, ALICE, attackers),
        ATTACKER_SUMMONING_SICK,
    );
}

#[test]
fn arena_of_glory_mana_goes_to_a_creature_spell_before_other_mana() {
    let mut state = game();
    arena_mana(&mut state);
    add_mana(&mut state, ALICE, ManaType::Red, 2);

    let piker = cast_piker(&mut state);

    assert!(state.has_effective_keyword(piker, &Keyword::Haste));
    let red = &state.get_player(ALICE).unwrap().mana_pool.red;
    assert_eq!(red.unrestricted, 2);
    assert!(red.restricted.iter().all(|mana| mana.amount == 0));
}

#[test]
fn an_exerted_arena_of_glory_stays_tapped_in_the_next_untap_step_of_its_controller() {
    let mut state = game();
    let arena = arena_mana(&mut state);
    assert!(state.objects[&arena].tapped);

    state.advance_turn();
    state.advance_turn();

    // CR 701.43a
    assert!(state.objects[&arena].tapped);
    state.advance_turn();
    state.advance_turn();
    assert!(!state.objects[&arena].tapped);
}

#[test]
fn blood_moon_leaves_arena_of_glory_only_the_mana_ability_of_a_mountain() {
    let mut state = game();
    let arena = permanent(&mut state, ALICE, "Arena of Glory");
    cast_blood_moon(&mut state);
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    assert_illegal(
        activate_mana_ability(&mut state, ALICE, arena, SECOND_ABILITY),
        INVALID_ABILITY_INDEX,
    );
    activate_mana_ability(&mut state, ALICE, arena, TAP_FOR_MANA).unwrap();
    assert_eq!(red_mana(&state), 2);
}

#[test]
fn blood_moon_takes_the_search_ability_from_a_fetch_land() {
    let mut state = game();
    let mesa = permanent(&mut state, ALICE, "Arid Mesa");
    cast_blood_moon(&mut state);

    // CR 305.7: the first ability is now the mana ability of a Mountain.
    assert_illegal(
        activate_ability(&mut state, ALICE, mesa, FETCH_ABILITY, vec![], &[]),
        MANA_ABILITY_ACTION,
    );
    let actions = for_player(&state, ALICE);
    assert!(actions.contains(&LegalAction::ActivateManaAbility {
        object_id: mesa,
        ability_index: TAP_FOR_MANA,
        mana_produced: vec![ManaProduction::new(ManaType::Red, 1)],
        costs: vec![AbilityCost::TapSelf],
        sacrifice_candidates: vec![],
    }));
    assert!(!actions
        .iter()
        .any(|action| matches!(action, LegalAction::ActivateAbility { .. })));
}

#[test]
fn eldrazi_temple_mana_pays_for_a_colorless_eldrazi_spell_from_the_pool() {
    let mut state = game();
    let temple = permanent(&mut state, ALICE, "Eldrazi Temple");
    activate_mana_ability(&mut state, ALICE, temple, SECOND_ABILITY).unwrap();
    add_mana(&mut state, ALICE, ManaType::Colorless, 2);
    let seer = in_hand(&mut state, ALICE, "Thought-Knot Seer");

    cast(&mut state, ALICE, seer, vec![]).unwrap();

    assert!(state.stack.contains(&seer));
    assert!(state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .colorless
        .restricted
        .iter()
        .all(|mana| mana.amount == 0));
}

#[test]
fn eldrazi_temple_mana_does_not_pay_for_another_spell() {
    let mut state = game();
    let temple = permanent(&mut state, ALICE, "Eldrazi Temple");
    activate_mana_ability(&mut state, ALICE, temple, SECOND_ABILITY).unwrap();
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    let piker = in_hand(&mut state, ALICE, "Goblin Piker");

    assert_illegal(cast(&mut state, ALICE, piker, vec![]), NOT_ENOUGH_MANA);
}
