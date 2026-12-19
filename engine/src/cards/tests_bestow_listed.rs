use super::tests_support::{
    add_mana, answer, game, in_graveyard, in_hand, object, permanent, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::legality::castable_ways;
use crate::engine::legal_actions::{for_player, LegalAction, TargetRequirement};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::effect::TargetKind;
use crate::game::mana::ManaType;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{DecisionAnswer, GameState};

const PHOENIX: &str = "Detective's Phoenix";
/// Two cards with a total mana value of 6, which the bestow cost exiles.
const EVIDENCE_SIX: [&str; 2] = ["Seasoned Pyromancer", "Seasoned Pyromancer"];
/// Protection from black and from red. The Phoenix is red.
const PROTECTED_FROM_RED: &str = "Sanctifier en-Vec";
const BESTOW_FROM_HAND: CastWay = CastWay::Alternative(0);
const BESTOW_FROM_GRAVEYARD: CastWay = CastWay::Alternative(1);

fn evidence(state: &mut GameState) -> Vec<ObjectId> {
    EVIDENCE_SIX
        .iter()
        .map(|name| in_graveyard(state, ALICE, name))
        .collect()
}

/// Alice's cast action for the card and its bestow target. `None` when
/// the card has no cast action.
fn cast_action(
    state: &GameState,
    card: ObjectId,
) -> Option<(Vec<TargetRequirement>, Option<TargetRequirement>)> {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                target_requirements,
                bestow_target,
                ..
            } if object_id == card => Some((target_requirements, bestow_target)),
            _ => None,
        })
}

fn is_on_stack_with(state: &GameState, spell: ObjectId, target: &SpellTarget) -> bool {
    state.stack.entries().iter().any(|entry| {
        matches!(entry.kind, StackEntryKind::Spell { object_id } if object_id == spell)
            && entry.targets == [target.clone()]
    })
}

// CR 702.103a, 303.4a
#[test]
fn a_card_with_bestow_lists_each_creature_the_bestowed_spell_can_target() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, PHOENIX);
    evidence(&mut state);
    let mine = permanent(&mut state, ALICE, "Grizzly Bears");
    permanent(&mut state, ALICE, "Swamp");
    let theirs = permanent(&mut state, BOB, "Grizzly Bears");

    let (requirements, bestow_target) = cast_action(&state, phoenix).unwrap();

    assert_eq!(requirements, vec![], "the creature spell has no target");
    assert_eq!(
        bestow_target,
        Some(TargetRequirement {
            kinds: vec![TargetKind::Creature],
            legal_targets: vec![object(mine), object(theirs)],
            relation: None,
        })
    );
}

// CR 702.16b
#[test]
fn a_creature_with_protection_from_the_card_is_not_a_bestow_target() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, PHOENIX);
    evidence(&mut state);
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    permanent(&mut state, BOB, PROTECTED_FROM_RED);

    let (_, bestow_target) = cast_action(&state, phoenix).unwrap();

    assert_eq!(bestow_target.unwrap().legal_targets, vec![object(bears)]);
}

#[test]
fn a_bestow_cost_that_cannot_be_paid_lists_no_bestow_target() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, PHOENIX);
    permanent(&mut state, ALICE, "Grizzly Bears");

    let (_, bestow_target) = cast_action(&state, phoenix).unwrap();

    assert_eq!(bestow_target, None);
}

// CR 601.2c: the creature spell is still castable.
#[test]
fn a_card_with_no_creature_to_bestow_on_lists_no_bestow_target() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, PHOENIX);
    evidence(&mut state);
    permanent(&mut state, BOB, PROTECTED_FROM_RED);

    let (_, bestow_target) = cast_action(&state, phoenix).unwrap();

    assert_eq!(bestow_target, None);
    assert_eq!(
        castable_ways(&state, ALICE, phoenix).unwrap(),
        vec![CastWay::Normal],
        "the caster is not asked to choose bestow"
    );
}

// CR 601.2c: bestow is the only way to cast the card from the graveyard.
#[test]
fn a_card_that_can_only_be_bestowed_is_not_listed_with_no_creature_to_target() {
    let mut state = game();
    let phoenix = in_graveyard(&mut state, ALICE, PHOENIX);
    evidence(&mut state);
    permanent(&mut state, ALICE, "Swamp");

    assert_eq!(cast_action(&state, phoenix), None);
    assert!(castable_ways(&state, ALICE, phoenix).is_err());
}

#[test]
fn the_cast_accepts_each_listed_bestow_target_and_refuses_another_permanent() {
    let mut state = game();
    let phoenix = in_graveyard(&mut state, ALICE, PHOENIX);
    let evidence = evidence(&mut state);
    permanent(&mut state, ALICE, "Grizzly Bears");
    permanent(&mut state, BOB, "Grizzly Bears");
    let swamp = permanent(&mut state, ALICE, "Swamp");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    let bestow = |target: SpellTarget| CastRequest {
        object_id: phoenix,
        targets: Some(vec![target]),
        way: Some(BESTOW_FROM_GRAVEYARD),
        cost_objects: Some(evidence.clone()),
        ..Default::default()
    };

    let (_, bestow_target) = cast_action(&state, phoenix).unwrap();
    let listed = bestow_target.unwrap().legal_targets;

    assert_eq!(listed.len(), 2);
    for target in listed {
        let mut trial = state.clone();
        cast_spell_with(&mut trial, ALICE, bestow(target.clone())).unwrap();
        assert!(is_on_stack_with(&trial, phoenix, &target));
    }
    assert!(cast_spell_with(&mut state.clone(), ALICE, bestow(object(swamp))).is_err());
}

/// The cast action of the API has the targets and no way to cast. The
/// server asks for the cost, and then for the cards the cost exiles.
#[test]
fn a_cast_with_a_listed_bestow_target_is_bestowed_once_the_bestow_cost_is_chosen() {
    let mut state = game();
    let phoenix = in_hand(&mut state, ALICE, PHOENIX);
    let evidence = evidence(&mut state);
    permanent(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    let (_, bestow_target) = cast_action(&state, phoenix).unwrap();
    let target = bestow_target.unwrap().legal_targets[0].clone();
    let ways = castable_ways(&state, ALICE, phoenix).unwrap();
    let bestow = ways
        .iter()
        .position(|way| *way == BESTOW_FROM_HAND)
        .unwrap();

    let request = CastRequest {
        object_id: phoenix,
        targets: Some(vec![target.clone()]),
        ..Default::default()
    };
    cast_spell_with(&mut state, ALICE, request).unwrap();
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![u32::try_from(bestow).unwrap()]),
    );
    answer(
        &mut state,
        ALICE,
        DecisionAnswer::Objects(evidence.into_iter().map(object).collect()),
    );

    assert!(is_on_stack_with(&state, phoenix, &target));
}
