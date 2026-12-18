use std::collections::{BTreeSet, HashMap};

use super::{cast_spell, pass_priority, resolve_choice, ActionError};
use crate::cards::card_by_name;
use crate::game::ability::{Abilities, StaticAbility, TriggeredAbility};
use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::effect::{Effect, PlayerSpec, TargetKind, TargetSpec, Value};
use crate::game::event::{EventModification, PendingTrigger, TriggerEvent};
use crate::game::mana::ManaCost;
use crate::game::phases_and_steps::Phase;
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::tests_helper::{add_object, two_player_game};
use crate::game::state::{AnswerContinuation, DecisionAnswer, GameState, PlayerZones};
use crate::game::zone::ZoneType;

pub(crate) const ALICE: &str = "alice";
pub(crate) const BOB: &str = "bob";
pub(crate) const TRIGGER_DESCRIPTION: &str = "test trigger";

const ONE_LIFE: u32 = 1;
const FIRST_OPTION: u32 = 0;

/// Alice is the active player and has priority in her first main phase.
/// The registered card named `name`.
pub(crate) fn registered(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("{name} is not registered"))
        .clone()
}

pub(crate) fn main_phase_game() -> GameState {
    let mut state = two_player_game();
    state.phase = Phase::PrecombatMain;
    state
}

/// A spell that costs no mana, so a test casts it with an empty payment.
pub(crate) fn free_spell(card_type: CardType, effect: Effect) -> CardDefinition {
    CardDefinition {
        name: "Test Spell".into(),
        mana_cost: Some(ManaCost { symbols: vec![] }),
        card_types: vec![card_type],
        spell_effect: Some(effect),
        ..Default::default()
    }
}

pub(crate) fn creature(power: i32, toughness: i32) -> CardDefinition {
    CardDefinition {
        name: "Test Creature".into(),
        mana_cost: Some(ManaCost { symbols: vec![] }),
        card_types: vec![CardType::Creature],
        power: Some(power),
        toughness: Some(toughness),
        ..Default::default()
    }
}

pub(crate) fn land() -> CardDefinition {
    CardDefinition {
        name: "Test Land".into(),
        card_types: vec![CardType::Land],
        ..Default::default()
    }
}

/// A permanent with one replacement effect that changes how it enters.
pub(crate) fn with_entry_modification(
    mut definition: CardDefinition,
    modification: EventModification,
) -> CardDefinition {
    let ability = StaticAbility::Replacement {
        applies_to: TriggerEvent::EntersZone {
            zone: ZoneType::Battlefield,
        },
        filters: vec![],
        modification,
        is_self_replacement: true,
    };
    definition.abilities.static_abilities = HashMap::from([(ZoneType::Battlefield, vec![ability])]);
    definition
}

/// A permanent whose one ability triggers on `trigger` with `effect`.
pub(crate) fn with_trigger(trigger: TriggerEvent, effect: Effect) -> CardDefinition {
    let ability = TriggeredAbility {
        trigger,
        filters: vec![],
        effect,
        needs_targets: false,
        target_optional: false,
        description: TRIGGER_DESCRIPTION.into(),
    };
    CardDefinition {
        name: "Test Enchantment".into(),
        card_types: vec![CardType::Enchantment],
        abilities: Abilities {
            triggered: HashMap::from([(ZoneType::Battlefield, vec![ability])]),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(crate) fn in_hand(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = add_object(state, owner, definition);
    hand_mut(state, owner).insert(id);
    id
}

pub(crate) fn on_battlefield(
    state: &mut GameState,
    owner: &str,
    definition: CardDefinition,
) -> ObjectId {
    let id = add_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

/// Puts new cards in `owner`'s library. The last one is the top card.
pub(crate) fn in_library(state: &mut GameState, owner: &str, count: usize) -> Vec<ObjectId> {
    (0..count)
        .map(|_| {
            let id = add_object(state, owner, land());
            zones_mut(state, owner).library.push(id);
            id
        })
        .collect()
}

pub(crate) fn graveyard(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].graveyard.clone()
}

pub(crate) fn life(state: &GameState, player_id: &str) -> i32 {
    state
        .get_player(player_id)
        .unwrap_or_else(|| panic!("unknown player: {player_id}"))
        .life_total
}

pub(crate) fn chosen(index: usize, kind: TargetKind) -> TargetSpec {
    TargetSpec::Chosen {
        index,
        valid_kinds: vec![kind],
    }
}

pub(crate) fn object_targets(ids: &[ObjectId]) -> Vec<SpellTarget> {
    ids.iter().copied().map(SpellTarget::Object).collect()
}

/// Passes for each player in turn until the top of the stack resolves or
/// the step ends.
pub(crate) fn pass_all(state: &mut GameState) -> Result<(), ActionError> {
    for _ in 0..state.living_turn_order.len() {
        let player_id = state.priority_player().id.clone();
        pass_priority(state, &player_id)?;
    }
    Ok(())
}

/// Alice casts a free instant with `effect` and both players pass.
pub(crate) fn cast_and_resolve(
    state: &mut GameState,
    effect: Effect,
    targets: Vec<SpellTarget>,
) -> Result<ObjectId, ActionError> {
    let spell = in_hand(state, ALICE, free_spell(CardType::Instant, effect));
    cast_spell(state, ALICE, spell, &[], targets)?;
    pass_all(state)?;
    Ok(spell)
}

/// Puts an ability of `source_id` that `controller` controls on the stack.
pub(crate) fn push_ability(
    state: &mut GameState,
    controller: &str,
    source_id: ObjectId,
    effect: Effect,
    targets: Vec<SpellTarget>,
) {
    let mut entry = StackEntry {
        kind: StackEntryKind::Ability {
            source_id,
            effect: Box::new(effect),
            description: TRIGGER_DESCRIPTION.into(),
            triggered: true,
        },
        controller: controller.into(),
        targets,
        target_epochs: vec![],
        mode_choices: vec![],
        x: 0,
        id: 0,
        source_stay: None,
    };
    entry.target_epochs = state.target_epochs(&entry.targets);
    state.stack.push(entry);
}

pub(crate) fn pending_trigger(
    source_id: ObjectId,
    controller: &str,
    effect: Effect,
) -> PendingTrigger {
    PendingTrigger {
        source_id,
        controller: controller.into(),
        effect,
        needs_targets: false,
        target_optional: false,
        description: TRIGGER_DESCRIPTION.into(),
    }
}

pub(crate) fn gain_life_trigger(source_id: ObjectId, controller: &str) -> PendingTrigger {
    pending_trigger(
        source_id,
        controller,
        Effect::GainLife {
            amount: Value::Constant(ONE_LIFE),
            player: PlayerSpec::Controller,
        },
    )
}

pub(crate) fn assert_illegal(result: Result<(), ActionError>, message: &str) {
    match result {
        Err(ActionError::Illegal(actual)) => assert_eq!(actual, message),
        other => panic!("expected the illegal action {message:?}, got {other:?}"),
    }
}

pub(crate) fn assert_unimplemented(result: Result<(), ActionError>, what: &str) {
    match result {
        Err(ActionError::Unimplemented(actual)) => assert_eq!(actual, what),
        other => panic!("expected {what:?} to be unimplemented, got {other:?}"),
    }
}

fn zones_mut<'a>(state: &'a mut GameState, owner: &str) -> &'a mut PlayerZones {
    state
        .player_zones
        .get_mut(owner)
        .unwrap_or_else(|| panic!("unknown player: {owner}"))
}

fn hand_mut<'a>(state: &'a mut GameState, owner: &str) -> &'a mut BTreeSet<ObjectId> {
    &mut zones_mut(state, owner).hand
}

/// CR 603.3b: answers each question of which triggered ability goes on the
/// stack next with the first option, so the abilities keep the order they
/// triggered in.
pub(crate) fn keep_trigger_order(state: &mut GameState) {
    while let Some(decision) = state.pending_decision.as_ref() {
        if !matches!(
            decision.continuation.answer,
            AnswerContinuation::TriggerFirst { .. }
        ) {
            return;
        }
        let player_id = decision.player_id.clone();
        resolve_choice(state, &player_id, DecisionAnswer::Modes(vec![FIRST_OPTION])).unwrap();
    }
}
