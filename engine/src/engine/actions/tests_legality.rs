use std::slice;

use super::ability_cost::pay_fixed_costs;
use super::combat::{BLOCKERS_ALREADY_DECLARED, NOT_DEFENDING_PLAYER};
use super::legality::{
    check_declare_blockers, is_legal_target, legal_targets, CHOICE_PENDING, NOT_ENOUGH_LIFE,
    NOT_SORCERY_SPEED,
};
use super::tests_support::{
    assert_illegal, creature, in_hand, land, main_phase_game, object_targets, on_battlefield,
    ALICE, BOB,
};
use super::{cast_spell, pass_priority, play_land};
use crate::game::ability::AbilityCost;
use crate::game::card::{CardDefinition, CardType};
use crate::game::effect::TargetKind;
use crate::game::keyword::Keyword;
use crate::game::phases_and_steps::{CombatStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, AttackTarget, AttackerInfo, CombatState, Continuation, DecisionKind,
    GameState, PendingDecision,
};

const MORE_LIFE_THAN_A_PLAYER_HAS: u32 = 21;

fn of_type(card_type: CardType) -> CardDefinition {
    CardDefinition {
        name: "Test Permanent".into(),
        card_types: vec![card_type],
        ..Default::default()
    }
}

/// Alice attacks Bob with one creature and Bob has not declared blockers.
fn game_in_declare_blockers() -> GameState {
    let mut state = main_phase_game();
    let attacker = on_battlefield(&mut state, ALICE, creature(2, 2));
    state.phase = Phase::Combat(CombatStep::DeclareBlockers);
    state.combat = Some(CombatState {
        attackers: vec![AttackerInfo {
            object_id: attacker,
            target: AttackTarget::Player(BOB.into()),
        }],
        blockers: vec![],
        blockers_declared: false,
        ..Default::default()
    });
    state
}

#[test]
fn a_land_cannot_be_played_in_the_turn_of_another_player() {
    let mut state = main_phase_game();
    let his_land = in_hand(&mut state, BOB, land());
    pass_priority(&mut state, ALICE).unwrap();

    assert_illegal(play_land(&mut state, BOB, his_land), NOT_SORCERY_SPEED);
    assert!(state.is_in_hand(BOB, his_land));
}

#[test]
fn each_kind_of_target_matches_its_card_type() {
    let kinds = [
        (TargetKind::Creature, CardType::Creature),
        (TargetKind::Planeswalker, CardType::Planeswalker),
        (TargetKind::Battle, CardType::Battle),
        (TargetKind::Artifact, CardType::Artifact),
        (TargetKind::Enchantment, CardType::Enchantment),
        (TargetKind::Land, CardType::Land),
    ];
    for (kind, card_type) in &kinds {
        let mut state = main_phase_game();
        let matching = on_battlefield(&mut state, BOB, of_type(*card_type));
        let other_type = kinds
            .iter()
            .map(|(_, other)| *other)
            .find(|other| other != card_type)
            .unwrap();
        let other = on_battlefield(&mut state, BOB, of_type(other_type));

        assert_eq!(
            legal_targets(&state, ALICE, slice::from_ref(kind)),
            object_targets(&[matching])
        );
        assert_eq!(
            legal_targets(&state, ALICE, &[TargetKind::Permanent]),
            object_targets(&[matching, other])
        );
    }
}

#[test]
fn a_player_is_a_target_only_while_in_the_game() {
    let mut state = main_phase_game();
    let bob = SpellTarget::Player(BOB.into());
    assert!(is_legal_target(&state, ALICE, &[TargetKind::Player], &bob));
    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &bob
    ));

    state.eliminate_player(BOB);

    assert!(!is_legal_target(&state, ALICE, &[TargetKind::Player], &bob));
}

#[test]
fn a_card_in_a_hand_is_not_a_permanent_target() {
    let mut state = main_phase_game();
    let card = SpellTarget::Object(in_hand(&mut state, BOB, creature(1, 1)));

    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &card
    ));
    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Permanent],
        &card
    ));
}

#[test]
fn a_spell_on_the_stack_is_a_spell_target() {
    let mut state = main_phase_game();
    let spell = in_hand(&mut state, ALICE, creature(1, 1));
    cast_spell(&mut state, ALICE, spell, &[], vec![]).unwrap();

    assert_eq!(
        legal_targets(&state, BOB, &[TargetKind::Spell]),
        object_targets(&[spell])
    );
    assert!(legal_targets(&state, BOB, &[TargetKind::Creature]).is_empty());
}

#[test]
fn hexproof_stops_only_the_opponents_of_the_controller() {
    let mut state = main_phase_game();
    let mut definition = creature(1, 1);
    definition.keywords.insert(Keyword::Hexproof, 1);
    let hexproof = SpellTarget::Object(on_battlefield(&mut state, BOB, definition));

    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &hexproof
    ));
    assert!(is_legal_target(
        &state,
        BOB,
        &[TargetKind::Creature],
        &hexproof
    ));
}

#[test]
fn only_a_defending_player_who_has_not_declared_can_declare_blockers() {
    let mut state = game_in_declare_blockers();

    check_declare_blockers(&state, BOB).unwrap();
    assert_illegal(check_declare_blockers(&state, ALICE), NOT_DEFENDING_PLAYER);

    state
        .combat
        .as_mut()
        .unwrap()
        .blockers_declared_by
        .insert(BOB.into());
    assert_illegal(
        check_declare_blockers(&state, BOB),
        BLOCKERS_ALREADY_DECLARED,
    );
}

#[test]
fn a_pending_choice_blocks_the_declaration_of_blockers() {
    let mut state = game_in_declare_blockers();
    state.pending_decision = Some(PendingDecision {
        player_id: ALICE.into(),
        kind: DecisionKind::YesNo,
        prompt: String::new(),
        continuation: Continuation::after(AnswerContinuation::Continue),
    });

    assert_illegal(check_declare_blockers(&state, BOB), CHOICE_PENDING);
}

#[test]
fn no_cost_is_paid_when_a_later_cost_cannot_be_paid() {
    let mut state = main_phase_game();
    let source = on_battlefield(&mut state, ALICE, land());
    let costs = [
        AbilityCost::TapSelf,
        AbilityCost::PayLife(MORE_LIFE_THAN_A_PLAYER_HAS),
    ];

    assert_illegal(
        pay_fixed_costs(&mut state, ALICE, source, &costs),
        NOT_ENOUGH_LIFE,
    );
    assert!(!state.objects[&source].tapped);
}
