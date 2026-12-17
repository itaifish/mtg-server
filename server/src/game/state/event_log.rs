use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::game::card::{CardInstance, CardType, ObjectId};
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::zone::ZoneType;

use super::GameState;

pub const EVENT_LOG_CAPACITY: usize = 50;

const UNKNOWN_OBJECT: &str = "an unknown object";
const NAME_SEPARATOR: &str = ", ";
const CARD_PLACEHOLDER: &str = "{card}";
const OWNER_PLACEHOLDER: &str = "{owner}";
const CONTROLLER_PLACEHOLDER: &str = "{controller}";
/// CR 305.1: only a land played as the special action is played.
const LAND_PLAYED: &str = "{controller} played {card}";
const PUT_ONTO_BATTLEFIELD: &str = "{card} was put onto the battlefield";

const PHASE_NAMES: [(Phase, &str); 13] = [
    (Phase::Beginning(BeginningStep::Untap), "untap step"),
    (Phase::Beginning(BeginningStep::Upkeep), "upkeep step"),
    (Phase::Beginning(BeginningStep::Draw), "draw step"),
    (Phase::PrecombatMain, "precombat main phase"),
    (
        Phase::Combat(CombatStep::BeginningOfCombat),
        "beginning of combat step",
    ),
    (
        Phase::Combat(CombatStep::DeclareAttackers),
        "declare attackers step",
    ),
    (
        Phase::Combat(CombatStep::DeclareBlockers),
        "declare blockers step",
    ),
    (
        Phase::Combat(CombatStep::FirstStrikeDamage),
        "first strike damage step",
    ),
    (
        Phase::Combat(CombatStep::CombatDamage),
        "combat damage step",
    ),
    (Phase::Combat(CombatStep::EndOfCombat), "end of combat step"),
    (Phase::PostcombatMain, "postcombat main phase"),
    (Phase::Ending(EndingStep::End), "end step"),
    (Phase::Ending(EndingStep::Cleanup), "cleanup step"),
];

/// Which objects a row of `ZONE_CHANGE_TEXT` describes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Subject {
    Any,
    Creature,
    Land,
}

/// The text for a zone change, by the zone the object left and the zone it
/// entered. The first row that matches wins. A change with no row is not
/// logged: a move between a library and a hand would name a hidden card, and
/// a spell that leaves the stack was logged when it was cast. A land play
/// is `LAND_PLAYED` instead.
const ZONE_CHANGE_TEXT: [(Option<ZoneType>, ZoneType, Subject, &str); 13] = [
    (
        Some(ZoneType::Hand),
        ZoneType::Battlefield,
        Subject::Land,
        PUT_ONTO_BATTLEFIELD,
    ),
    (
        Some(ZoneType::Hand),
        ZoneType::Battlefield,
        Subject::Any,
        "{card} entered the battlefield",
    ),
    (
        None,
        ZoneType::Battlefield,
        Subject::Any,
        "{card} entered the battlefield",
    ),
    (
        Some(ZoneType::Graveyard),
        ZoneType::Battlefield,
        Subject::Any,
        "{card} returned to the battlefield",
    ),
    (
        Some(ZoneType::Library),
        ZoneType::Battlefield,
        Subject::Any,
        PUT_ONTO_BATTLEFIELD,
    ),
    (
        Some(ZoneType::Battlefield),
        ZoneType::Graveyard,
        Subject::Creature,
        "{card} died",
    ),
    (
        Some(ZoneType::Battlefield),
        ZoneType::Graveyard,
        Subject::Any,
        "{card} was put into {owner}'s graveyard",
    ),
    (
        Some(ZoneType::Battlefield),
        ZoneType::Exile,
        Subject::Any,
        "{card} was exiled",
    ),
    (
        Some(ZoneType::Battlefield),
        ZoneType::Hand,
        Subject::Any,
        "{card} returned to {owner}'s hand",
    ),
    (
        Some(ZoneType::Battlefield),
        ZoneType::Library,
        Subject::Any,
        "{card} was put into {owner}'s library",
    ),
    (
        Some(ZoneType::Hand),
        ZoneType::Graveyard,
        Subject::Any,
        "{owner} discarded {card}",
    ),
    (
        Some(ZoneType::Library),
        ZoneType::Graveyard,
        Subject::Any,
        "{owner} milled {card}",
    ),
    (
        Some(ZoneType::Graveyard),
        ZoneType::Exile,
        Subject::Any,
        "{card} was exiled from {owner}'s graveyard",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub sequence: u64,
    text: String,
}

impl LogEntry {
    pub fn display_text(&self) -> String {
        self.text.clone()
    }
}

/// The latest things that happened in the game, as text every player may
/// read. Holds at most `EVENT_LOG_CAPACITY` entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventLog {
    entries: VecDeque<LogEntry>,
    next_sequence: u64,
}

impl EventLog {
    /// Oldest first.
    pub fn entries(&self) -> impl Iterator<Item = &LogEntry> {
        self.entries.iter()
    }

    fn record(&mut self, text: String) {
        if self.entries.len() == EVENT_LOG_CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(LogEntry {
            sequence: self.next_sequence,
            text,
        });
        self.next_sequence += 1;
    }
}

impl GameState {
    pub(super) fn log_event(&mut self, event: &GameEvent) {
        let Some(text) = self.describe_event(event) else {
            return;
        };
        self.event_log.record(text);
    }

    /// `None` for an event that the log leaves out. Mana production is left
    /// out because one spell can take many mana abilities to pay for.
    fn describe_event(&self, event: &GameEvent) -> Option<String> {
        match event {
            GameEvent::ZoneChange {
                object_id,
                from,
                to,
                owner,
                controller,
            } => self.describe_zone_change(*object_id, *from, *to, owner, controller),
            GameEvent::DamageDealt {
                source_id,
                target,
                amount,
                ..
            } => Some(format!(
                "{} dealt {amount} damage to {}",
                self.object_name(*source_id),
                match target {
                    DamageTarget::Player(player_id) => self.player_name(player_id),
                    DamageTarget::Object(object_id) => self.object_name(*object_id),
                }
            )),
            GameEvent::LifeGained { player_id, amount } => Some(format!(
                "{} gained {amount} life",
                self.player_name(player_id)
            )),
            GameEvent::LifeLost { player_id, amount } => Some(format!(
                "{} lost {amount} life",
                self.player_name(player_id)
            )),
            GameEvent::CardDrawn { player_id } => {
                Some(format!("{} drew a card", self.player_name(player_id)))
            }
            GameEvent::ManaAdded { .. } => None,
            GameEvent::SpellCast {
                object_id,
                controller,
            } => Some(self.describe_spell_cast(*object_id, controller)),
            GameEvent::PhaseStarted {
                phase,
                active_player,
            } => PHASE_NAMES
                .iter()
                .find(|(named, _)| named == phase)
                .map(|(_, name)| {
                    format!(
                        "Turn {}, {}: {name}",
                        self.turn_number,
                        self.player_name(active_player)
                    )
                }),
            GameEvent::LoreCountersAdded {
                object_id, after, ..
            } => Some(format!(
                "{} has {after} lore counter(s)",
                self.object_name(*object_id)
            )),
            GameEvent::BecameTarget { .. }
            | GameEvent::CountersPut { .. }
            | GameEvent::EnteredTapped { .. }
            | GameEvent::BecameTapped { .. }
            | GameEvent::BecameBlocked { .. } => None,
            GameEvent::Sacrificed {
                object_id,
                controller,
            } => Some(format!(
                "{} sacrificed {}",
                self.player_name(controller),
                self.object_name(*object_id)
            )),
            GameEvent::Attacking {
                player_id,
                attackers,
            } => Some(format!(
                "{} attacked with {}",
                self.player_name(player_id),
                attackers
                    .iter()
                    .map(|(object_id, _)| self.object_name(*object_id))
                    .collect::<Vec<_>>()
                    .join(NAME_SEPARATOR)
            )),
        }
    }

    fn describe_zone_change(
        &self,
        object_id: ObjectId,
        from: Option<ZoneType>,
        to: ZoneType,
        owner: &str,
        controller: &str,
    ) -> Option<String> {
        let card = self.objects.get(&object_id);
        let is_land_play = to == ZoneType::Battlefield && self.land_play == Some(object_id);
        let template = if is_land_play {
            Some(LAND_PLAYED)
        } else {
            ZONE_CHANGE_TEXT
                .iter()
                .find(|(row_from, row_to, subject, _)| {
                    *row_from == from && *row_to == to && subject_matches(*subject, card)
                })
                .map(|(_, _, _, template)| *template)
        };
        template.map(|template| {
            template
                .replace(CARD_PLACEHOLDER, &self.object_name(object_id))
                .replace(OWNER_PLACEHOLDER, &self.player_name(owner))
                .replace(CONTROLLER_PLACEHOLDER, &self.player_name(controller))
        })
    }

    fn describe_spell_cast(&self, object_id: ObjectId, controller: &str) -> String {
        let cast = format!(
            "{} cast {}",
            self.player_name(controller),
            self.object_name(object_id)
        );
        let targets: Vec<String> = self
            .stack
            .entries()
            .iter()
            .rev()
            .find(|entry| {
                matches!(&entry.kind, StackEntryKind::Spell { object_id: spell } if *spell == object_id)
            })
            .map(|entry| {
                entry
                    .targets
                    .iter()
                    .map(|target| match target {
                        SpellTarget::Player(player_id) => self.player_name(player_id),
                        SpellTarget::Object(target_id) => self.object_name(*target_id),
                    })
                    .collect()
            })
            .unwrap_or_default();
        if targets.is_empty() {
            cast
        } else {
            format!("{cast} targeting {}", targets.join(NAME_SEPARATOR))
        }
    }

    /// The id stands in for a player who is not in the game.
    fn player_name(&self, player_id: &str) -> String {
        self.get_player(player_id)
            .map_or(player_id, |player| player.name.as_str())
            .to_string()
    }

    fn object_name(&self, object_id: ObjectId) -> String {
        self.objects
            .get(&object_id)
            .map_or(UNKNOWN_OBJECT, |card| card.definition.name.as_str())
            .to_string()
    }
}

fn subject_matches(subject: Subject, card: Option<&CardInstance>) -> bool {
    let has_type = |card_type: CardType| {
        card.is_some_and(|card| card.definition.card_types.contains(&card_type))
    };
    match subject {
        Subject::Any => true,
        Subject::Creature => has_type(CardType::Creature),
        Subject::Land => has_type(CardType::Land),
    }
}
