use super::tests_support::{attack_bob, declare_attackers_step, give_keyword, ALICE, BOB};
use super::{declare_attackers, required_attackers, MUST_ATTACK};
use crate::engine::actions::tests_support::assert_illegal;
use crate::engine::actions::{pass_priority, set_auto_pass};
use crate::engine::legal_actions::{for_player, LegalAction};
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::state::tests_helper::add_creature;
use crate::game::state::AutoPassMode;

#[test]
fn a_creature_that_attacks_each_combat_if_able_is_a_required_attacker() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);

    assert_eq!(required_attackers(&state, ALICE), vec![attacker]);
    assert_illegal(declare_attackers(&mut state, ALICE, vec![]), MUST_ATTACK);
}

#[test]
fn a_required_attacker_does_not_stop_a_legal_declaration() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    let other = add_creature(&mut state, ALICE, 1, 1);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);

    declare_attackers(&mut state, ALICE, vec![attack_bob(attacker)]).unwrap();

    assert!(state.combat.is_some());
    assert!(!state.objects[&other].tapped);
}

#[test]
fn a_required_attacker_that_is_tapped_or_summoning_sick_need_not_attack() {
    let mut state = declare_attackers_step();
    let tapped = add_creature(&mut state, ALICE, 2, 2);
    let sick = add_creature(&mut state, ALICE, 3, 3);
    give_keyword(&mut state, tapped, Keyword::AttacksEachCombat);
    give_keyword(&mut state, sick, Keyword::AttacksEachCombat);
    state.objects.get_mut(&tapped).unwrap().tapped = true;
    state.objects.get_mut(&sick).unwrap().summoning_sick = true;

    assert!(required_attackers(&state, ALICE).is_empty());
    declare_attackers(&mut state, ALICE, vec![]).unwrap();
}

#[test]
fn passing_cannot_declare_no_attackers_while_a_creature_must_attack() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);

    assert_illegal(pass_priority(&mut state, ALICE), MUST_ATTACK);
    assert!(state.combat.is_none());
    assert!(state.has_priority(ALICE));
}

#[test]
fn passing_declares_no_attackers_after_the_required_attacker_left() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);
    state.send_to_graveyard(attacker);

    pass_priority(&mut state, ALICE).unwrap();

    assert!(state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.attackers.is_empty()));
}

#[test]
fn the_required_attacker_cannot_be_left_out_with_auto_pass_on() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);
    set_auto_pass(
        &mut state,
        ALICE,
        AutoPassMode::UntilPhase(Phase::Combat(CombatStep::DeclareAttackers)),
    )
    .unwrap();

    let actions = for_player(&state, ALICE);

    assert!(state.has_priority(ALICE));
    assert!(!actions.contains(&LegalAction::PassPriority));
    assert!(actions
        .iter()
        .any(|action| matches!(action, LegalAction::DeclareAttackers { .. })));
}

#[test]
fn a_pass_is_listed_without_a_required_attacker() {
    let mut state = declare_attackers_step();
    add_creature(&mut state, ALICE, 2, 2);

    assert!(for_player(&state, ALICE).contains(&LegalAction::PassPriority));
    pass_priority(&mut state, ALICE).unwrap();
}

#[test]
fn the_opponent_can_pass_while_the_active_player_must_declare() {
    let mut state = declare_attackers_step();
    let attacker = add_creature(&mut state, ALICE, 2, 2);
    give_keyword(&mut state, attacker, Keyword::AttacksEachCombat);
    if state.has_priority(BOB) {
        pass_priority(&mut state, BOB).unwrap();
    }
}
