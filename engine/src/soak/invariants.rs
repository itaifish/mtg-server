use std::collections::BTreeMap;

use serde_json::Value;

use crate::game::card::{ObjectId, PlayerId};
use crate::game::phases_and_steps::{BeginningStep, Phase};
use crate::game::stack::StackEntryKind;
use crate::game::state::{GameState, GameStatus};

use super::failure::{Failure, FailureKind, Invariant};

/// CR 704.5c
const LETHAL_POISON: u32 = 10;
const FIRST_TURN: u32 = 1;

/// What the invariants compare a later state against.
#[derive(Debug, Clone)]
pub(crate) struct Baseline {
    cards_per_owner: BTreeMap<PlayerId, usize>,
}

impl Baseline {
    pub(crate) fn of(state: &GameState) -> Self {
        Self {
            cards_per_owner: cards_per_owner(state),
        }
    }
}

/// The turn and step an action started in, so the check can tell that the
/// game moved to a new step.
pub(crate) type StepMark = (u32, Phase);

pub(crate) fn step_mark(state: &GameState) -> StepMark {
    (state.turn_number, state.phase)
}

/// Checks the state after one action. `before` is where the action started.
/// The JSON round trip takes most of the time of a check, so the caller says
/// when to run it.
pub(crate) fn check(
    state: &GameState,
    baseline: &Baseline,
    before: StepMark,
    round_trip: bool,
) -> Result<(), Failure> {
    zone_membership(state)?;
    unique_ids(state)?;
    stack_consistent(state)?;
    life_processed(state)?;
    mana_emptied(state, before)?;
    no_priority_in_untap(state)?;
    card_counts(state, baseline)?;
    if round_trip {
        serialization_round_trip(state)?;
    }
    Ok(())
}

fn violation(invariant: Invariant, message: String) -> Failure {
    Failure::new(FailureKind::Invariant(invariant), message)
}

fn zone_contents(state: &GameState) -> Vec<(&'static str, ObjectId)> {
    let mut contents: Vec<(&'static str, ObjectId)> = vec![];
    for zones in state.player_zones.values() {
        contents.extend(zones.library.iter().map(|id| ("library", *id)));
        contents.extend(zones.hand.iter().map(|id| ("hand", *id)));
        contents.extend(zones.graveyard.iter().map(|id| ("graveyard", *id)));
        contents.extend(zones.sideboard.iter().map(|id| ("sideboard", *id)));
    }
    contents.extend(state.battlefield.iter().map(|id| ("battlefield", *id)));
    contents.extend(state.exile.iter().map(|id| ("exile", *id)));
    contents.extend(
        state
            .command
            .iter()
            .filter(|id| !state.objects.get(id).is_some_and(|card| card.is_emblem))
            .map(|id| ("command", *id)),
    );
    contents.extend(
        state
            .stack
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                StackEntryKind::Spell { object_id } => Some(("stack", object_id)),
                StackEntryKind::Ability { .. } => None,
            }),
    );
    contents
}

fn zone_membership(state: &GameState) -> Result<(), Failure> {
    let mut zones_of: BTreeMap<ObjectId, Vec<&'static str>> = BTreeMap::new();
    for (zone, id) in zone_contents(state) {
        zones_of.entry(id).or_default().push(zone);
    }
    for (id, zones) in &zones_of {
        if !state.objects.contains_key(id) {
            return Err(violation(
                Invariant::ZoneMembership,
                format!("object {id} is in {zones:?} and does not exist"),
            ));
        }
        if zones.len() != 1 {
            return Err(violation(
                Invariant::ZoneMembership,
                format!("{} is in {zones:?}", name(state, *id)),
            ));
        }
    }
    match state.objects.keys().find(|id| {
        !zones_of.contains_key(id) && !state.objects.get(id).is_some_and(|card| card.is_emblem)
    }) {
        Some(id) => Err(violation(
            Invariant::ZoneMembership,
            format!("{} is in no zone", name(state, *id)),
        )),
        None => Ok(()),
    }
}

fn unique_ids(state: &GameState) -> Result<(), Failure> {
    for (key, card) in &state.objects {
        if card.id != *key {
            return Err(violation(
                Invariant::DuplicateId,
                format!("object stored at {key} has id {}", card.id),
            ));
        }
        if *key >= state.next_object_id {
            return Err(violation(
                Invariant::DuplicateId,
                format!(
                    "object {key} is not below the next id {}",
                    state.next_object_id
                ),
            ));
        }
    }
    Ok(())
}

fn stack_consistent(state: &GameState) -> Result<(), Failure> {
    for entry in state.stack.entries() {
        if state.get_player(&entry.controller).is_none() {
            return Err(violation(
                Invariant::StackInconsistent,
                format!(
                    "a stack entry is controlled by unknown {}",
                    entry.controller
                ),
            ));
        }
        if let StackEntryKind::Spell { object_id } = entry.kind {
            if !state.objects.contains_key(&object_id) {
                return Err(violation(
                    Invariant::StackInconsistent,
                    format!("the spell {object_id} on the stack does not exist"),
                ));
            }
        }
    }
    Ok(())
}

/// State-based actions run before a player gets priority (CR 117.5), so a
/// player who can act must not be at 0 life or 10 poison.
fn life_processed(state: &GameState) -> Result<(), Failure> {
    if state.status != GameStatus::InProgress || state.pending_decision.is_some() {
        return Ok(());
    }
    let unprocessed = state.players.iter().find(|player| {
        !player.has_lost && (player.life_total <= 0 || player.poison_counters >= LETHAL_POISON)
    });
    match unprocessed {
        Some(player) => Err(violation(
            Invariant::UnprocessedLife,
            format!(
                "{} has {} life and {} poison and has not lost",
                player.id, player.life_total, player.poison_counters
            ),
        )),
        None => Ok(()),
    }
}

fn mana_emptied(state: &GameState, before: StepMark) -> Result<(), Failure> {
    if step_mark(state) == before {
        return Ok(());
    }
    match state
        .players
        .iter()
        .find(|player| !player.mana_pool.is_empty())
    {
        Some(player) => Err(violation(
            Invariant::ManaPoolNotEmptied,
            format!(
                "{} kept {:?} from {before:?} into {:?}",
                player.id,
                player.mana_pool,
                step_mark(state)
            ),
        )),
        None => Ok(()),
    }
}

/// The first turn starts in its untap step, which has nothing to untap,
/// and players reveal opening-hand cards there, so only later turns count.
fn no_priority_in_untap(state: &GameState) -> Result<(), Failure> {
    let waits_in_untap = state.status == GameStatus::InProgress
        && state.pending_decision.is_none()
        && state.phase == Phase::Beginning(BeginningStep::Untap)
        && state.turn_number > FIRST_TURN;
    if waits_in_untap {
        return Err(violation(
            Invariant::PriorityInUntapStep,
            format!(
                "{} has priority in the untap step of turn {}",
                state.priority_player().id,
                state.turn_number
            ),
        ));
    }
    Ok(())
}

/// CR 111.1, 707.10: tokens and copies of spells are not cards.
fn cards_per_owner(state: &GameState) -> BTreeMap<PlayerId, usize> {
    let mut counts: BTreeMap<PlayerId, usize> = BTreeMap::new();
    for card in state
        .objects
        .values()
        .filter(|card| !card.is_token() && !card.is_copy && !card.is_emblem)
    {
        *counts.entry(card.owner.clone()).or_default() += 1;
    }
    counts
}

/// CR 800.4a: the cards of a player who leaves the game leave with them.
fn card_counts(state: &GameState, baseline: &Baseline) -> Result<(), Failure> {
    let counts = cards_per_owner(state);
    for (owner, expected) in &baseline.cards_per_owner {
        let left_the_game = state.get_player(owner).is_none_or(|player| player.has_lost);
        let actual = counts.get(owner).copied().unwrap_or_default();
        if !left_the_game && actual != *expected {
            return Err(violation(
                Invariant::CardCountChanged,
                format!("{owner} owns {actual} cards, expected {expected}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn serialization_round_trip(state: &GameState) -> Result<(), Failure> {
    let failure = |message: String| violation(Invariant::SerializationRoundTrip, message);
    let written = serde_json::to_value(state).map_err(|error| failure(error.to_string()))?;
    let restored: GameState =
        serde_json::from_value(written.clone()).map_err(|error| failure(error.to_string()))?;
    let rewritten = serde_json::to_value(&restored).map_err(|error| failure(error.to_string()))?;
    if rewritten == written {
        return Ok(());
    }
    Err(failure(first_difference(&written, &rewritten, "state")))
}

fn first_difference(left: &Value, right: &Value, path: &str) -> String {
    match (left, right) {
        (Value::Object(left), Value::Object(right)) => left
            .iter()
            .find(|(key, value)| right.get(*key) != Some(value))
            .map(|(key, value)| match right.get(key) {
                Some(other) => first_difference(value, other, &format!("{path}.{key}")),
                None => format!("{path}.{key} is missing after the round trip"),
            })
            .unwrap_or_else(|| format!("{path} gained keys after the round trip")),
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => left
            .iter()
            .zip(right)
            .enumerate()
            .find(|(_, (a, b))| a != b)
            .map(|(index, (a, b))| first_difference(a, b, &format!("{path}[{index}]")))
            .unwrap_or_default(),
        _ => format!("{path}: {left} became {right}"),
    }
}

fn name(state: &GameState, id: ObjectId) -> String {
    state
        .objects
        .get(&id)
        .map(|card| format!("{} ({id})", card.definition.name))
        .unwrap_or_else(|| id.to_string())
}
