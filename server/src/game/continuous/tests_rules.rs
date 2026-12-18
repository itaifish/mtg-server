use std::collections::HashMap;

use super::{
    AffectedSelector, CastWindow, ContinuousEffect, CostChanges, Duration, Layer, Modification,
    RuleAbility, RuleEffectKind, SpellFilter, CANT_CAST_FROM_ZONE, CANT_CAST_SPELLS,
    SPELL_LIMIT_REACHED,
};
use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::ControllerFilter;
use crate::game::event::TriggerPlayerRef;
use crate::game::phases_and_steps::{BeginningStep, EndingStep, Phase};
use crate::game::state::tests_helper::{add_creature, add_object, two_player_game};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn rule_source(state: &mut GameState, owner: &str, rule: RuleAbility) -> ObjectId {
    let definition = CardDefinition {
        name: "Test Artifact".into(),
        card_types: vec![CardType::Artifact],
        abilities: Abilities {
            static_abilities: HashMap::from([(
                ZoneType::Battlefield,
                vec![StaticAbility::from(rule)],
            )]),
            ..Default::default()
        },
        ..Default::default()
    };
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

fn noncreature_tax() -> RuleAbility {
    RuleAbility::SpellsCostMore {
        spells: SpellFilter {
            controller: ControllerFilter::Any,
            card_types: vec![],
            excluded_card_types: vec![CardType::Creature],
            colors: vec![],
            colorless: false,
            min_mana_value: None,
        },
        amount: 1,
    }
}

#[test]
fn opponents_cannot_cast_spells_during_the_turn_of_the_controller() {
    let mut state = two_player_game();
    rule_source(
        &mut state,
        ALICE,
        RuleAbility::CantCastSpells {
            who: TriggerPlayerRef::Opponent,
            window: CastWindow::DuringYourTurn,
        },
    );

    assert_eq!(
        state.cast_prohibition(BOB, ZoneType::Hand),
        Some(CANT_CAST_SPELLS)
    );
    assert_eq!(state.cast_prohibition(ALICE, ZoneType::Hand), None);

    state.active_player_index = 1;
    assert_eq!(state.cast_prohibition(BOB, ZoneType::Hand), None);
}

#[test]
fn a_spell_limit_counts_the_spells_a_player_cast_this_turn() {
    let mut state = two_player_game();
    rule_source(&mut state, ALICE, RuleAbility::MaxSpellsPerTurn(1));
    assert_eq!(state.cast_prohibition(BOB, ZoneType::Hand), None);

    state.record_spell_cast(BOB, false);

    assert_eq!(
        state.cast_prohibition(BOB, ZoneType::Hand),
        Some(SPELL_LIMIT_REACHED)
    );
    assert_eq!(state.cast_prohibition(ALICE, ZoneType::Hand), None);
}

#[test]
fn a_zone_ban_stops_casts_from_that_zone_only() {
    let mut state = two_player_game();
    rule_source(
        &mut state,
        ALICE,
        RuleAbility::CantCastFrom(vec![ZoneType::Graveyard, ZoneType::Library]),
    );

    assert_eq!(
        state.cast_prohibition(BOB, ZoneType::Graveyard),
        Some(CANT_CAST_FROM_ZONE)
    );
    assert_eq!(state.cast_prohibition(BOB, ZoneType::Hand), None);
}

#[test]
fn an_effect_that_stops_one_player_ends_at_cleanup() {
    let mut state = two_player_game();
    state.add_rule_effect(
        RuleEffectKind::PlayerCantCastSpells(BOB.into()),
        Duration::UntilEndOfTurn,
    );
    assert_eq!(
        state.cast_prohibition(BOB, ZoneType::Hand),
        Some(CANT_CAST_SPELLS)
    );
    assert_eq!(state.cast_prohibition(ALICE, ZoneType::Hand), None);

    let battlefield = state.battlefield.clone();
    state.continuous_effects.cleanup_end_of_turn(&battlefield);

    assert_eq!(state.cast_prohibition(BOB, ZoneType::Hand), None);
}

#[test]
fn cost_changes_add_up_and_follow_the_spell_filter() {
    let mut state = two_player_game();
    rule_source(&mut state, ALICE, noncreature_tax());
    rule_source(&mut state, BOB, noncreature_tax());
    rule_source(
        &mut state,
        ALICE,
        RuleAbility::SpellsCostLess {
            spells: SpellFilter {
                controller: ControllerFilter::You,
                card_types: vec![CardType::Creature],
                excluded_card_types: vec![],
                colors: vec![],
                colorless: false,
                min_mana_value: None,
            },
            amount: 2,
        },
    );

    assert_eq!(
        state.spell_cost_changes(BOB, &[CardType::Instant]),
        CostChanges {
            increase: 2,
            reduction: 0,
            floor: None
        }
    );
    assert_eq!(
        state.spell_cost_changes(ALICE, &[CardType::Creature]),
        CostChanges {
            increase: 0,
            reduction: 2,
            floor: None
        }
    );
    assert_eq!(
        state.spell_cost_changes(BOB, &[CardType::Creature]),
        CostChanges::default()
    );
}

#[test]
fn a_cost_floor_applies_only_while_its_source_is_untapped() {
    let mut state = two_player_game();
    let source = rule_source(
        &mut state,
        ALICE,
        RuleAbility::SpellCostFloor {
            minimum: 3,
            while_untapped: true,
        },
    );
    assert_eq!(
        state.spell_cost_changes(BOB, &[CardType::Instant]).floor,
        Some(3)
    );

    state.objects.get_mut(&source).unwrap().tapped = true;

    assert_eq!(
        state.spell_cost_changes(BOB, &[CardType::Instant]).floor,
        None
    );
}

#[test]
fn a_rule_ability_stops_when_its_source_loses_its_abilities() {
    let mut state = two_player_game();
    let source = rule_source(&mut state, ALICE, RuleAbility::MaxSpellsPerTurn(0));
    assert!(state.cast_prohibition(BOB, ZoneType::Hand).is_some());

    state.add_continuous_effect(ContinuousEffect::new(
        source,
        Layer::Ability,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(source),
        Modification::RemoveAbilities,
    ));

    assert_eq!(state.cast_prohibition(BOB, ZoneType::Hand), None);
}

#[test]
fn a_permission_to_cast_from_exile_is_for_one_player_and_one_card() {
    let mut state = two_player_game();
    let card = add_object(&mut state, BOB, CardDefinition::default());
    let other = add_object(&mut state, BOB, CardDefinition::default());
    state.exile.extend([card, other]);

    state.add_rule_effect(
        RuleEffectKind::MayCast {
            object: state.object_epoch(card).unwrap(),
            player: ALICE.into(),
        },
        Duration::UntilEndOfTurn,
    );

    assert!(state.may_cast_from_exile(ALICE, card));
    assert!(!state.may_cast_from_exile(BOB, card));
    assert!(!state.may_cast_from_exile(ALICE, other));
}

#[test]
fn a_permission_to_play_from_exile_ends_when_the_card_changes_zones() {
    let mut state = two_player_game();
    let card = add_object(&mut state, BOB, CardDefinition::default());
    state.exile.insert(card);
    state.add_rule_effect(
        RuleEffectKind::MayPlay {
            object: state.object_epoch(card).unwrap(),
            player: ALICE.into(),
        },
        Duration::UntilEndOfTurn,
    );

    assert!(state.may_play_from_exile(ALICE, card));
    assert!(state.may_cast_from_exile(ALICE, card));

    state.move_object(card, ZoneType::Graveyard);
    state.move_object(card, ZoneType::Exile);

    assert!(!state.may_play_from_exile(ALICE, card));
    assert!(!state.may_cast_from_exile(ALICE, card));
}

#[test]
fn a_permission_to_cast_from_exile_ends_when_the_card_changes_zones() {
    let mut state = two_player_game();
    let card = add_object(&mut state, BOB, CardDefinition::default());
    state.exile.insert(card);
    state.add_rule_effect(
        RuleEffectKind::MayCast {
            object: state.object_epoch(card).unwrap(),
            player: ALICE.into(),
        },
        Duration::UntilEndOfTurn,
    );

    assert!(state.may_cast_from_exile(ALICE, card));

    state.move_object(card, ZoneType::Graveyard);
    state.move_object(card, ZoneType::Exile);

    assert!(!state.may_cast_from_exile(ALICE, card));
}

#[test]
fn an_exerted_permanent_stays_tapped_for_one_untap_step_of_its_controller() {
    let mut state = two_player_game();
    let exerted = add_creature(&mut state, ALICE, 2, 2);
    let other = add_creature(&mut state, ALICE, 2, 2);
    for id in [exerted, other] {
        state.objects.get_mut(&id).unwrap().tapped = true;
    }
    state.exert(exerted);

    // Bob's turn, then Alice's untap step.
    state.phase = Phase::Ending(EndingStep::Cleanup);
    state.advance_turn();
    assert!(state.objects[&exerted].tapped);
    state.advance_turn();
    // CR 502.4: the untap step gives no priority, so the turn waits in the
    // upkeep.
    assert_eq!(state.phase, Phase::Beginning(BeginningStep::Upkeep));
    assert!(state.objects[&exerted].tapped);
    assert!(!state.objects[&other].tapped);

    // CR 701.43a: only the next untap step.
    state.advance_turn();
    state.advance_turn();
    assert!(!state.objects[&exerted].tapped);
}
