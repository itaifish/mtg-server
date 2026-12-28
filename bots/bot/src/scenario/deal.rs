//! The environment of a scenario game before its first step.

use std::collections::BTreeSet;

use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::state::GameState;
use mtg_env::{preset_lists, Env, EnvConfig, EnvFault};
use thiserror::Error;

use crate::scenario::{Deal, Scenario, SeatSlots, OPENING_HAND};
use crate::seeds::{domain, index};

/// The salts that separate the draws of a recipe deal.
const SLOT_DRAW: &[u8] = b"slot";
const SHUFFLE_DRAW: &[u8] = b"shuffle";

#[derive(Debug, Error)]
pub enum DealError {
    #[error(transparent)]
    Fault(#[from] EnvFault),
    #[error("the {seat} seat's hand and library hold no more copies of {card:?}")]
    NoCopy { seat: &'static str, card: String },
    #[error("the {seat} seat's hand and library hold no card for slot {slot:?}")]
    EmptySlot { seat: &'static str, slot: String },
    #[error("the game has no zones for the {seat} seat")]
    NoZones { seat: &'static str },
    #[error("the recipe has {slots} hand slots, and an opening hand holds {max} cards")]
    TooManySlots { slots: usize, max: usize },
}

/// A dealt game with its first decision listed.
#[derive(Debug, Clone)]
pub struct Dealt {
    pub env: Env,
    /// The card the game drew for each slot of a recipe, by slot name.
    pub picks: Vec<(String, String)>,
}

fn name_of(state: &GameState, id: ObjectId) -> Option<&str> {
    state
        .objects
        .get(&id)
        .map(|card| card.definition.name.as_str())
}

/// Takes one card named `name` out of `pool`, the lowest object id first.
fn take(
    state: &GameState,
    pool: &mut BTreeSet<ObjectId>,
    name: &str,
    seat: Seat,
) -> Result<ObjectId, DealError> {
    let found = pool
        .iter()
        .copied()
        .find(|id| name_of(state, *id) == Some(name))
        .ok_or_else(|| DealError::NoCopy {
            seat: seat.name(),
            card: name.to_owned(),
        })?;
    pool.remove(&found);
    Ok(found)
}

/// Every card of `seat`'s hand and library.
fn deck(
    env: &Env,
    state: &GameState,
    seat: Seat,
) -> Result<(Vec<ObjectId>, Vec<ObjectId>), DealError> {
    let zones = state
        .player_zones
        .get(env.player_id(seat))
        .ok_or(DealError::NoZones { seat: seat.name() })?;
    Ok((zones.hand.iter().copied().collect(), zones.library.clone()))
}

/// Gives `seat` this hand and library. The top card of a library is its
/// last element, so `top` goes on in reverse.
fn place(
    env: &Env,
    state: &mut GameState,
    seat: Seat,
    hand: BTreeSet<ObjectId>,
    under: Vec<ObjectId>,
    top: Vec<ObjectId>,
) -> Result<(), DealError> {
    let player = env.player_id(seat);
    let zones = state
        .player_zones
        .get_mut(player)
        .ok_or(DealError::NoZones { seat: seat.name() })?;
    zones.hand = hand;
    zones.library = under.into_iter().chain(top.into_iter().rev()).collect();
    Ok(())
}

/// Gives `seat` a recipe hand in `state`. Each slot takes one of its cards
/// that the seat still has, each with the same chance. The rest of the
/// seat's deck is shuffled again, and its top cards fill the hand to
/// `OPENING_HAND`. Every draw hashes `game_seed`, so the seed gives the same
/// deal again. Returns the card of each slot.
fn fill_slots(
    env: &Env,
    state: &mut GameState,
    seat: Seat,
    slots: &SeatSlots,
    game_seed: u64,
) -> Result<Vec<(String, String)>, DealError> {
    if slots.hand.len() > OPENING_HAND {
        return Err(DealError::TooManySlots {
            slots: slots.hand.len(),
            max: OPENING_HAND,
        });
    }
    let (dealt_hand, dealt_library) = deck(env, state, seat)?;
    let mut pool: BTreeSet<ObjectId> = dealt_hand.into_iter().chain(dealt_library).collect();
    let seed = game_seed.to_le_bytes();
    let seat_code = [seat.code()];
    let mut picks = vec![];
    let mut taken = vec![];
    for (number, slot) in slots.hand.iter().chain(&slots.library_top).enumerate() {
        let held: Vec<&String> = slot
            .cards
            .iter()
            .filter(|name| {
                pool.iter()
                    .any(|id| name_of(state, *id) == Some(name.as_str()))
            })
            .collect();
        if held.is_empty() {
            return Err(DealError::EmptySlot {
                seat: seat.name(),
                slot: slot.name.clone(),
            });
        }
        let draw: [&[u8]; 4] = [&seed, &seat_code, SLOT_DRAW, &number.to_le_bytes()];
        let name = held[index(domain::RECIPE_DEAL, &draw, held.len())];
        taken.push(take(state, &mut pool, name, seat)?);
        picks.push((slot.name.clone(), name.clone()));
    }
    let top = taken.split_off(slots.hand.len());
    let mut hand: BTreeSet<ObjectId> = taken.into_iter().collect();
    // A Fisher-Yates shuffle from the last position down.
    let mut rest: Vec<ObjectId> = pool.into_iter().collect();
    for position in (1..rest.len()).rev() {
        let draw: [&[u8]; 4] = [&seed, &seat_code, SHUFFLE_DRAW, &position.to_le_bytes()];
        rest.swap(position, index(domain::RECIPE_DEAL, &draw, position + 1));
    }
    while hand.len() < OPENING_HAND {
        let Some(card) = rest.pop() else {
            break;
        };
        hand.insert(card);
    }
    place(env, state, seat, hand, rest, top)?;
    let player = env.player_id(seat);
    if let Some(player) = state.players.iter_mut().find(|known| known.id == player) {
        player.pregame.mulligan_count = 0;
    }
    Ok(picks)
}

/// The game of `scenario` once both seats kept their hands. A deal that
/// fixes no seed deals from `game_seed`.
pub fn deal(scenario: &Scenario, game_seed: u64, config: &EnvConfig) -> Result<Dealt, DealError> {
    let seed = scenario.fixed_seed().unwrap_or(game_seed);
    let dealt = Env::new(&preset_lists(scenario.matchup), seed, config)?;
    let recipe = match &scenario.deal {
        Deal::Seed(_) => {
            return Ok(Dealt {
                env: dealt,
                picks: vec![],
            })
        }
        Deal::Recipe(recipe) => recipe,
    };
    let mut state = dealt.starting_state().clone();
    let mut picks = vec![];
    for seat in Seat::ALL {
        let slots = &recipe.seats[seat.index()];
        if !slots.is_empty() {
            picks.extend(fill_slots(&dealt, &mut state, *seat, slots, seed)?);
        }
    }
    let mut env = Env::adopt(&state, config)?;
    env.open_decision()?;
    Ok(Dealt { env, picks })
}
