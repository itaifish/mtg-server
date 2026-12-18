use super::card_by_name;
use crate::engine::actions::combat::{declare_attackers, declare_blockers};
use crate::engine::actions::tests_support::{main_phase_game, pass_all};
use crate::engine::actions::{cast_spell_with, resolve_choice, ActionError};
use crate::game::card::{CardDefinition, CardInstance, ObjectId};
use crate::game::casting::CastRequest;
use crate::game::mana::ManaType;
use crate::game::phases_and_steps::{CombatStep, EndingStep, Phase};
use crate::game::stack::SpellTarget;
use crate::game::state::{AttackTarget, AttackerInfo, DecisionAnswer, DecisionKind, GameState};

pub(super) use crate::engine::actions::tests_support::{ALICE, BOB};

/// Alice is the active player and has priority in her first main phase.
pub(super) fn game() -> GameState {
    main_phase_game()
}

pub(super) fn definition(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone()
}

fn new_object(state: &mut GameState, owner: &str, definition: CardDefinition) -> ObjectId {
    let id = state.new_object_id();
    let mut card = CardInstance::new(id, owner, definition);
    card.summoning_sick = false;
    card.zone_timestamp = state.continuous_effects.take_timestamp();
    state.objects.insert(id, card);
    id
}

pub(super) fn in_hand(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = new_object(state, owner, definition(name));
    state.player_zones.get_mut(owner).unwrap().hand.insert(id);
    id
}

pub(super) fn in_graveyard(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    let id = new_object(state, owner, definition(name));
    state
        .player_zones
        .get_mut(owner)
        .unwrap()
        .graveyard
        .push(id);
    id
}

/// Puts new copies of the named cards in `owner`'s library. The last name
/// is the top card.
pub(super) fn in_library(state: &mut GameState, owner: &str, names: &[&str]) -> Vec<ObjectId> {
    names
        .iter()
        .map(|name| {
            let id = new_object(state, owner, definition(name));
            state.player_zones.get_mut(owner).unwrap().library.push(id);
            id
        })
        .collect()
}

/// A permanent that has been on the battlefield since before this turn. It
/// did not enter now, so nothing triggers.
pub(super) fn permanent(state: &mut GameState, owner: &str, name: &str) -> ObjectId {
    custom_permanent(state, owner, definition(name))
}

pub(super) fn custom_permanent(
    state: &mut GameState,
    owner: &str,
    definition: CardDefinition,
) -> ObjectId {
    let id = new_object(state, owner, definition);
    state.battlefield.insert(id);
    id
}

pub(super) fn add_mana(state: &mut GameState, player_id: &str, mana_type: ManaType, amount: u32) {
    state
        .get_player_mut(player_id)
        .unwrap()
        .mana_pool
        .add(mana_type, amount);
}

/// Casts the card for its mana cost and pays from the mana pool.
pub(super) fn cast(
    state: &mut GameState,
    player_id: &str,
    object_id: ObjectId,
    targets: Vec<SpellTarget>,
) -> Result<(), ActionError> {
    cast_spell_with(
        state,
        player_id,
        CastRequest {
            object_id,
            targets: Some(targets),
            ..Default::default()
        },
    )
}

/// Both players pass, so the top of the stack resolves.
pub(super) fn resolve(state: &mut GameState) {
    pass_all(state).unwrap();
}

pub(super) fn answer(state: &mut GameState, player_id: &str, answer: DecisionAnswer) {
    resolve_choice(state, player_id, answer).unwrap();
}

/// The first legal object of the pending object choice named `name`.
pub(super) fn object_named(state: &GameState, name: &str) -> SpellTarget {
    let Some(DecisionKind::ChooseObjects { legal, .. }) = state
        .pending_decision
        .as_ref()
        .map(|decision| &decision.kind)
    else {
        panic!("a choice of objects is pending");
    };
    legal
        .iter()
        .find(|target| match target {
            SpellTarget::Object(id) => state.objects[id].definition.name == name,
            SpellTarget::Player(_) => false,
        })
        .cloned()
        .unwrap_or_else(|| panic!("no object named {name} among {legal:?}"))
}

pub(super) fn object(id: ObjectId) -> SpellTarget {
    SpellTarget::Object(id)
}

pub(super) fn player(player_id: &str) -> SpellTarget {
    SpellTarget::Player(player_id.into())
}

/// Moves the game to Alice's declare attackers step and attacks Bob.
pub(super) fn attack_bob(state: &mut GameState, attackers: &[ObjectId]) {
    state.phase = Phase::Combat(CombatStep::DeclareAttackers);
    let attackers = attackers
        .iter()
        .map(|object_id| AttackerInfo {
            object_id: *object_id,
            target: AttackTarget::Player(BOB.into()),
        })
        .collect();
    declare_attackers(state, ALICE, attackers).unwrap();
}

/// Both players pass with an empty stack until the end step begins.
pub(super) fn go_to_end_step(state: &mut GameState) {
    while state.phase != Phase::Ending(EndingStep::End) {
        assert!(state.stack.is_empty(), "the stack must be empty to move on");
        let waits_for_blockers = state.phase == Phase::Combat(CombatStep::DeclareBlockers)
            && state
                .combat
                .as_ref()
                .is_some_and(|combat| !combat.blockers_declared && !combat.attackers.is_empty());
        if waits_for_blockers {
            declare_blockers(state, BOB, vec![]).unwrap();
        }
        resolve(state);
    }
}

pub(super) fn life(state: &GameState, player_id: &str) -> i32 {
    state.get_player(player_id).unwrap().life_total
}

pub(super) fn graveyard(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].graveyard.clone()
}

pub(super) fn hand(state: &GameState, owner: &str) -> Vec<ObjectId> {
    state.player_zones[owner].hand.iter().copied().collect()
}

pub(super) fn power_toughness(state: &GameState, object_id: ObjectId) -> (i32, i32) {
    let card = state.effective_card(object_id).unwrap();
    (card.power.unwrap(), card.toughness.unwrap())
}

pub(super) fn tokens_named(state: &GameState, name: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|id| {
            let card = &state.objects[id];
            card.is_token() && card.definition.name == name
        })
        .collect()
}
