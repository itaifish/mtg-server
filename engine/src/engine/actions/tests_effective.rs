use std::collections::HashMap;

use super::legality::{
    is_legal_target, legal_targets, ALREADY_TAPPED, ILLEGAL_TARGET, INVALID_ABILITY_INDEX,
    NOT_ON_BATTLEFIELD, SUMMONING_SICK,
};
use super::tests_support::{
    assert_illegal, cast_and_resolve, chosen, creature, land, main_phase_game, object_targets,
    on_battlefield, ALICE, BOB,
};
use super::{activate_mana_ability, play_land};
use crate::game::ability::{Abilities, AbilityCost, AbilityEffect, ActivatedAbility, PLAINS};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{AffectedSelector, ContinuousEffect, Duration, Layer, Modification};
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::{ControllerFilter, Effect, Filter, TargetKind};
use crate::game::keyword::Keyword;
use crate::game::mana::{ManaProduction, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::tests_helper::add_object;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const MOUNTAIN: &str = "Mountain";
const FIRST_ABILITY: usize = 0;
const SECOND_ABILITY: usize = 1;

fn effect_on(state: &mut GameState, object_id: ObjectId, layer: Layer, modification: Modification) {
    state.add_continuous_effect(ContinuousEffect::new(
        object_id,
        layer,
        Duration::UntilEndOfTurn,
        AffectedSelector::Object(object_id),
        modification,
    ));
}

fn grant(state: &mut GameState, object_id: ObjectId, keyword: Keyword) {
    effect_on(
        state,
        object_id,
        Layer::Ability,
        Modification::AddKeyword(keyword),
    );
}

fn animate(state: &mut GameState, object_id: ObjectId) {
    effect_on(
        state,
        object_id,
        Layer::Type,
        Modification::AddTypes {
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            supertypes: vec![],
        },
    );
    effect_on(
        state,
        object_id,
        Layer::PowerToughnessB,
        Modification::SetPT {
            power: 2,
            toughness: 2,
        },
    );
}

fn with_activated(
    mut definition: CardDefinition,
    abilities: Vec<ActivatedAbility>,
) -> CardDefinition {
    definition.abilities = Abilities {
        activated: HashMap::from([(ZoneType::Battlefield, abilities)]),
        ..Default::default()
    };
    definition
}

fn pool(state: &GameState, mana_type: ManaType) -> u32 {
    state
        .get_player(ALICE)
        .unwrap()
        .mana_pool
        .available(mana_type)
}

fn restricted(kind: TargetKind, controller: ControllerFilter, filters: Vec<Filter>) -> TargetKind {
    TargetKind::Extended(ExtendedTargetKind::Restricted {
        kind: Box::new(kind),
        controller,
        filters,
    })
}

#[test]
fn hexproof_from_an_effect_stops_an_opponent_from_targeting() {
    let mut state = main_phase_game();
    let theirs = on_battlefield(&mut state, BOB, creature(2, 2));
    grant(&mut state, theirs, Keyword::Hexproof);
    let target = SpellTarget::Object(theirs);

    // CR 702.11b
    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &target
    ));
    assert!(is_legal_target(
        &state,
        BOB,
        &[TargetKind::Creature],
        &target
    ));
}

#[test]
fn a_land_that_became_a_creature_is_a_creature_target() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, BOB, land());
    let target = SpellTarget::Object(land);
    assert!(!is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &target
    ));

    animate(&mut state, land);

    assert!(is_legal_target(
        &state,
        ALICE,
        &[TargetKind::Creature],
        &target
    ));
    assert!(is_legal_target(&state, ALICE, &[TargetKind::Land], &target));
}

#[test]
fn a_spell_cannot_be_cast_at_a_target_whose_type_an_effect_does_not_give() {
    let mut state = main_phase_game();
    let land = on_battlefield(&mut state, BOB, land());
    let destroy = Effect::Destroy {
        target: chosen(0, TargetKind::Creature),
    };

    let result = cast_and_resolve(&mut state, destroy, object_targets(&[land]));

    assert_illegal(result.map(|_| ()), ILLEGAL_TARGET);
}

#[test]
fn a_land_that_became_a_creature_this_turn_cannot_tap_for_mana() {
    let mut state = main_phase_game();
    let definition = with_activated(land(), vec![ActivatedAbility::tap_for(ManaType::Green)]);
    let land = on_battlefield(&mut state, ALICE, definition);
    state.objects.get_mut(&land).unwrap().summoning_sick = true;
    activate_mana_ability(&mut state, ALICE, land, FIRST_ABILITY).unwrap();
    state.objects.get_mut(&land).unwrap().tapped = false;

    animate(&mut state, land);

    // CR 302.6
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, land, FIRST_ABILITY),
        SUMMONING_SICK,
    );
}

#[test]
fn haste_from_an_effect_lets_a_new_creature_tap_for_mana() {
    let mut state = main_phase_game();
    let definition = with_activated(
        creature(1, 1),
        vec![ActivatedAbility::tap_for(ManaType::Green)],
    );
    let dork = on_battlefield(&mut state, ALICE, definition);
    state.objects.get_mut(&dork).unwrap().summoning_sick = true;

    grant(&mut state, dork, Keyword::Haste);

    // CR 702.10b
    activate_mana_ability(&mut state, ALICE, dork, FIRST_ABILITY).unwrap();
    assert_eq!(pool(&state, ManaType::Green), 1);
}

#[test]
fn a_land_that_is_a_mountain_by_an_effect_taps_for_red_only() {
    let mut state = main_phase_game();
    let definition = CardDefinition {
        subtypes: vec![PLAINS.into()],
        ..with_activated(land(), vec![ActivatedAbility::tap_for(ManaType::Blue)])
    };
    let land = on_battlefield(&mut state, ALICE, definition);
    effect_on(
        &mut state,
        land,
        Layer::Type,
        Modification::SetLandTypes(vec![MOUNTAIN.into()]),
    );

    // CR 305.7: the printed ability and the Plains ability are gone.
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, land, SECOND_ABILITY),
        INVALID_ABILITY_INDEX,
    );
    activate_mana_ability(&mut state, ALICE, land, FIRST_ABILITY).unwrap();
    assert_eq!(pool(&state, ManaType::Red), 1);
    assert_eq!(pool(&state, ManaType::Blue), 0);
}

#[test]
fn a_sacrifice_cost_of_a_mana_ability_puts_the_permanent_in_the_graveyard() {
    let mut state = main_phase_game();
    let ability = ActivatedAbility {
        costs: vec![AbilityCost::SacrificeSelf],
        effect: AbilityEffect::AddMana(vec![ManaProduction::new(ManaType::Colorless, 1)]),
        is_mana_ability: true,
        activate_only_as_sorcery: false,
        target_optional: false,
        condition: None,
        special_action: false,
    };
    let source = on_battlefield(
        &mut state,
        ALICE,
        with_activated(creature(0, 1), vec![ability]),
    );

    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();

    // CR 701.21a
    assert_eq!(pool(&state, ManaType::Colorless), 1);
    assert_eq!(state.player_zones[ALICE].graveyard, [source]);
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        NOT_ON_BATTLEFIELD,
    );
}

#[test]
fn an_exert_cost_keeps_the_permanent_tapped_through_the_next_untap_step() {
    let mut state = main_phase_game();
    let mut ability = ActivatedAbility::tap_for(ManaType::Red);
    ability.costs.push(AbilityCost::ExertSelf);
    let source = on_battlefield(&mut state, ALICE, with_activated(land(), vec![ability]));

    activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY).unwrap();
    state.advance_turn();
    state.advance_turn();

    // CR 701.43a
    assert!(state.objects[&source].tapped);
    assert_illegal(
        activate_mana_ability(&mut state, ALICE, source, FIRST_ABILITY),
        ALREADY_TAPPED,
    );
    state.advance_turn();
    state.advance_turn();
    assert!(!state.objects[&source].tapped);
}

#[test]
fn a_card_that_an_effect_does_not_make_a_land_cannot_be_played_as_one() {
    let mut state = main_phase_game();
    let card = add_object(&mut state, ALICE, creature(1, 1));
    state.player_zones.get_mut(ALICE).unwrap().hand.insert(card);

    assert!(play_land(&mut state, ALICE, card).is_err());
}

#[test]
fn target_opponent_is_a_player_other_than_the_controller() {
    let state = main_phase_game();
    let opponent = [TargetKind::Extended(ExtendedTargetKind::Opponent)];

    assert_eq!(
        legal_targets(&state, ALICE, &opponent),
        [SpellTarget::Player(BOB.into())]
    );
}

#[test]
fn a_card_in_a_graveyard_is_a_target_of_that_kind_only() {
    let mut state = main_phase_game();
    let card = add_object(&mut state, BOB, creature(1, 1));
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .graveyard
        .push(card);
    let in_play = on_battlefield(&mut state, BOB, creature(1, 1));
    let graveyard_card = [TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)];

    assert_eq!(
        legal_targets(&state, ALICE, &graveyard_card),
        [SpellTarget::Object(card)]
    );
    assert_eq!(
        legal_targets(&state, ALICE, &[TargetKind::Creature]),
        [SpellTarget::Object(in_play)]
    );
}

#[test]
fn a_restricted_target_checks_the_controller_and_the_filters_after_effects() {
    let mut state = main_phase_game();
    let mine = on_battlefield(&mut state, ALICE, creature(2, 2));
    let theirs = on_battlefield(&mut state, BOB, creature(2, 2));
    let their_land = on_battlefield(&mut state, BOB, land());
    let creature_an_opponent_controls = [restricted(
        TargetKind::Permanent,
        ControllerFilter::Opponent,
        vec![Filter::Extended(ExtendedFilter::CardType(
            CardType::Creature,
        ))],
    )];
    assert_eq!(
        legal_targets(&state, ALICE, &creature_an_opponent_controls),
        object_targets(&[theirs])
    );

    animate(&mut state, their_land);

    assert_eq!(
        legal_targets(&state, ALICE, &creature_an_opponent_controls),
        object_targets(&[theirs, their_land])
    );
    assert_eq!(
        legal_targets(&state, BOB, &creature_an_opponent_controls),
        object_targets(&[mine])
    );
}
