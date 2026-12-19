use std::fmt;

use std::collections::BTreeSet;

use crate::game::card::{CardType, ObjectId};
use crate::game::stack::StackEntryKind;
use crate::game::state::GameState;

use super::bot::BotAction;

/// One seat at the end of a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SeatSummary {
    pub(crate) seat: String,
    pub(crate) life: i32,
    pub(crate) library: usize,
    pub(crate) hand: usize,
    pub(crate) lands: usize,
    /// The nonland permanents by name, creatures with power and toughness.
    pub(crate) permanents: Vec<String>,
}

/// What the bot did in one turn and how the turn left the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TurnSummary {
    pub(crate) turn: u32,
    pub(crate) active: String,
    pub(crate) actions: Vec<String>,
    pub(crate) seats: Vec<SeatSummary>,
}

/// The turn-by-turn summary of one replayed game.
#[derive(Debug, Default)]
pub(crate) struct Trace {
    pub(crate) turns: Vec<TurnSummary>,
    /// The spells on the stack after the last step.
    spells: BTreeSet<ObjectId>,
}

fn seats(state: &GameState) -> Vec<SeatSummary> {
    state
        .players
        .iter()
        .map(|player| {
            let zones = state.player_zones.get(&player.id);
            let mut lands = 0;
            let mut permanents = vec![];
            for object_id in &state.battlefield {
                let Some(object) = state.objects.get(object_id) else {
                    continue;
                };
                if object.controller() != &player.id {
                    continue;
                }
                let Some(card) = state.effective_card(*object_id) else {
                    continue;
                };
                let name = &object.definition.name;
                if card.is_creature() {
                    permanents.push(format!(
                        "{name} {}/{}",
                        card.power.unwrap_or(0),
                        card.toughness.unwrap_or(0)
                    ));
                } else if card.card_types.contains(&CardType::Land) {
                    lands += 1;
                } else {
                    permanents.push(name.clone());
                }
            }
            permanents.sort();
            SeatSummary {
                seat: player.id.clone(),
                life: player.life_total,
                library: zones.map_or(0, |zones| zones.library.len()),
                hand: zones.map_or(0, |zones| zones.hand.len()),
                lands,
                permanents,
            }
        })
        .collect()
}

fn spells_on_the_stack(state: &GameState) -> BTreeSet<ObjectId> {
    state
        .stack
        .entries()
        .iter()
        .filter(|entry| matches!(entry.kind, StackEntryKind::Spell { .. }))
        .map(|entry| entry.id)
        .collect()
}

/// The actions that say how a game went. Passes, answers and pregame steps
/// are left out, and so is the start of a cast: the bot starts casts that
/// it cannot pay for, and a spell is listed once it is on the stack.
fn describe(action: &BotAction) -> Option<String> {
    match action {
        BotAction::PlayLand { player, card } => Some(format!("{player} plays {card}")),
        BotAction::Activate {
            player,
            card,
            ability_index,
        } => Some(format!("{player} activates {card} #{ability_index}")),
        BotAction::Attack { player, attackers } if *attackers > 0 => {
            Some(format!("{player} attacks with {attackers}"))
        }
        BotAction::Block { player, blockers } if *blockers > 0 => {
            Some(format!("{player} blocks with {blockers}"))
        }
        BotAction::Attack { .. }
        | BotAction::Block { .. }
        | BotAction::Cast { .. }
        | BotAction::Pregame(_)
        | BotAction::Reveal { .. }
        | BotAction::Answer { .. }
        | BotAction::Pass { .. } => None,
    }
}

impl Trace {
    /// Records the state after one bot step. The board of a turn is the
    /// board after the last step taken in it.
    pub(crate) fn observe(&mut self, state: &GameState, action: Option<&BotAction>) {
        if state.turn_number == 0 {
            return;
        }
        let is_new_turn = self
            .turns
            .last()
            .is_none_or(|turn| turn.turn != state.turn_number);
        if is_new_turn {
            self.turns.push(TurnSummary {
                turn: state.turn_number,
                active: state.active_player().id.clone(),
                actions: vec![],
                seats: vec![],
            });
        }
        let Some(current) = self.turns.last_mut() else {
            return;
        };
        let spells = spells_on_the_stack(state);
        for entry in state.stack.entries() {
            if spells.contains(&entry.id) && !self.spells.contains(&entry.id) {
                let name = state
                    .objects
                    .get(&entry.source_id())
                    .map_or("a spell", |card| card.definition.name.as_str());
                current
                    .actions
                    .push(format!("{} casts {name}", entry.controller));
            }
        }
        self.spells = spells;
        current.actions.extend(action.and_then(describe));
        current.seats = seats(state);
    }
}

impl fmt::Display for SeatSummary {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "{}: life {}, library {}, hand {}, lands {}, [{}]",
            self.seat,
            self.life,
            self.library,
            self.hand,
            self.lands,
            self.permanents.join(", ")
        )
    }
}

impl fmt::Display for TurnSummary {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(out, "turn {} ({})", self.turn, self.active)?;
        for action in &self.actions {
            writeln!(out, "    {action}")?;
        }
        for seat in &self.seats {
            writeln!(out, "  {seat}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Trace {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        for turn in &self.turns {
            write!(out, "{turn}")?;
        }
        Ok(())
    }
}
