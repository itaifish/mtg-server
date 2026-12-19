use std::collections::HashMap;

use crate::game::ability::{Abilities, StaticAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;
use crate::game::event::{EventModification, TriggerEvent, TriggerFilter};
use crate::game::state::tests_helper::{
    add_creature, add_object, add_watcher, triggers_from, two_player_game,
};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

const ALICE: &str = "alice";
const BOB: &str = "bob";

pub(super) fn dies() -> TriggerEvent {
    TriggerEvent::ZoneTransition {
        from: ZoneType::Battlefield,
        to: ZoneType::Graveyard,
    }
}

pub(super) fn with_replacement(
    mut definition: CardDefinition,
    ability: StaticAbility,
) -> CardDefinition {
    definition.abilities = Abilities {
        static_abilities: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
        ..Default::default()
    };
    definition
}

pub(super) fn enchantment() -> CardDefinition {
    CardDefinition {
        name: "Test Enchantment".into(),
        card_types: vec![CardType::Enchantment],
        ..Default::default()
    }
}

/// "If a card or token would be put into a graveyard from anywhere, exile
/// it instead."
pub(super) fn graveyard_hate(state: &mut GameState, owner: &str) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Graveyard,
        },
        filters: vec![],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: false,
    };
    let id = add_object(state, owner, with_replacement(enchantment(), ability));
    state.battlefield.insert(id);
    id
}

/// A creature with "If this creature would die, exile it instead."
fn exiled_when_it_dies(state: &mut GameState, owner: &str) -> ObjectId {
    let ability = StaticAbility::Replacement {
        applies_to: dies(),
        filters: vec![TriggerFilter::IsSelf],
        modification: EventModification::RedirectToZone(ZoneType::Exile),
        is_self_replacement: true,
    };
    let definition = CardDefinition {
        card_types: vec![CardType::Creature],
        power: Some(2),
        toughness: Some(2),
        ..Default::default()
    };
    let id = add_object(state, owner, with_replacement(definition, ability));
    state.battlefield.insert(id);
    id
}

#[test]
fn a_card_that_would_go_to_a_graveyard_from_anywhere_is_exiled_instead() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    let creature = add_creature(&mut state, BOB, 2, 2);
    let discarded = add_object(&mut state, BOB, CardDefinition::default());
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .hand
        .insert(discarded);

    state.send_to_graveyard(creature);
    state.move_object(discarded, ZoneType::Graveyard);

    assert!(state.exile.contains(&creature) && state.exile.contains(&discarded));
    assert!(state.player_zones[BOB].graveyard.is_empty());
}

#[test]
fn a_replaced_death_does_not_trigger_dies_abilities() {
    let mut state = two_player_game();
    graveyard_hate(&mut state, ALICE);
    let watcher = add_watcher(&mut state, ALICE, dies(), vec![]);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.send_to_graveyard(creature);

    // CR 614.6: the creature never died.
    assert_eq!(triggers_from(&state, watcher), 0);
}

#[test]
fn the_replacement_ends_when_its_source_leaves() {
    let mut state = two_player_game();
    let hate = graveyard_hate(&mut state, ALICE);
    let creature = add_creature(&mut state, BOB, 2, 2);

    state.move_object(hate, ZoneType::Hand);
    state.send_to_graveyard(creature);

    assert_eq!(state.player_zones[BOB].graveyard, [creature]);
}

#[test]
fn a_self_replacement_exiles_its_source_and_no_other_creature() {
    let mut state = two_player_game();
    let special = exiled_when_it_dies(&mut state, ALICE);
    let plain = add_creature(&mut state, ALICE, 2, 2);

    state.send_to_graveyard(special);
    state.send_to_graveyard(plain);

    assert!(state.exile.contains(&special));
    assert_eq!(state.player_zones[ALICE].graveyard, [plain]);
}

#[test]
fn a_self_replacement_does_not_change_a_return_to_hand() {
    let mut state = two_player_game();
    let special = exiled_when_it_dies(&mut state, ALICE);

    state.move_object(special, ZoneType::Hand);

    assert!(state.player_zones[ALICE].hand.contains(&special));
}

#[test]
fn an_effect_exiles_one_creature_if_it_would_die_this_turn() {
    let mut state = two_player_game();
    let marked = add_creature(&mut state, BOB, 2, 2);
    let other = add_creature(&mut state, BOB, 2, 2);
    let object = state.object_epoch(marked).unwrap();
    state.add_rule_effect(
        RuleEffectKind::ExileInsteadOfDying(object),
        Duration::UntilEndOfTurn,
    );

    state.send_to_graveyard(marked);
    state.send_to_graveyard(other);

    assert!(state.exile.contains(&marked));
    assert_eq!(state.player_zones[BOB].graveyard, [other]);
}

#[test]
fn an_effect_of_another_permanent_changes_how_a_matching_permanent_enters() {
    let mut state = two_player_game();
    let creatures_enter_tapped = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![TriggerFilter::ObjectMatches(vec![Filter::Extended(
            ExtendedFilter::CardType(CardType::Creature),
        )])],
        modification: EventModification::EntersTapped,
        is_self_replacement: false,
    };
    let source = add_object(
        &mut state,
        ALICE,
        with_replacement(enchantment(), creatures_enter_tapped),
    );
    state.battlefield.insert(source);
    let creature = add_object(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Creature],
            ..Default::default()
        },
    );
    let land = add_object(
        &mut state,
        BOB,
        CardDefinition {
            card_types: vec![CardType::Land],
            ..Default::default()
        },
    );

    assert!(matches!(
        state.entry_modifications(creature)[..],
        [EventModification::EntersTapped]
    ));
    assert!(state.entry_modifications(land).is_empty());
}
