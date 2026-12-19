use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::game::card::{CardInstance, CardType, ObjectId};
use crate::game::casting::AlternativeCostKind;
use crate::game::counter::CounterType;
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::text::with_article;
use crate::game::zone::ZoneType;

use super::{GameState, LETHAL_POISON_COUNTERS};

pub const EVENT_LOG_CAPACITY: usize = 50;

const UNKNOWN_OBJECT: &str = "an unknown object";
const NAME_SEPARATOR: &str = ", ";
const NAME_WITH_COMMA_SEPARATOR: &str = "; ";
const LAST_NAME_SEPARATOR: &str = " and ";
const LOSS_REASON_LIFE: &str = "life total of 0 or less";
const LOSS_REASON_EMPTY_LIBRARY: &str = "drew from an empty library";
const LOSS_REASON_POISON: &str = "ten or more poison counters";
const LOSS_REASON_EFFECT: &str = "a card's effect";
const ONE_COUNTER: u32 = 1;
const ONE_CARD: usize = 1;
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
const ZONE_CHANGE_TEXT: [(Option<ZoneType>, ZoneType, Subject, &str); 17] = [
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
        Some(ZoneType::Exile),
        ZoneType::Battlefield,
        Subject::Any,
        "{card} returned to the battlefield from exile",
    ),
    (
        Some(ZoneType::Stack),
        ZoneType::Battlefield,
        Subject::Any,
        "{card} entered the battlefield",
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
        "{card} was put into {owner}'s graveyard from their library",
    ),
    (
        Some(ZoneType::Graveyard),
        ZoneType::Exile,
        Subject::Any,
        "{card} was exiled from {owner}'s graveyard",
    ),
    (
        Some(ZoneType::Hand),
        ZoneType::Exile,
        Subject::Any,
        "{card} was exiled from {owner}'s hand",
    ),
    (
        Some(ZoneType::Library),
        ZoneType::Exile,
        Subject::Any,
        "{card} was exiled from {owner}'s library",
    ),
];

/// CR 118.9: how the cast line names the alternative cost that was paid.
const ALTERNATIVE_COST_TEXT: [(AlternativeCostKind, &str); 11] = [
    (AlternativeCostKind::Dash, "for its dash cost"),
    (AlternativeCostKind::Escape, "with escape"),
    (AlternativeCostKind::Evoke, "for its evoke cost"),
    (AlternativeCostKind::Warp, "for its warp cost"),
    (AlternativeCostKind::Sacrifice, "for its alternative cost"),
    (AlternativeCostKind::Bestow, "for its bestow cost"),
    (AlternativeCostKind::Flashback, "with flashback"),
    (AlternativeCostKind::Impending, "for its impending cost"),
    (AlternativeCostKind::Delve, "with delve"),
    (AlternativeCostKind::Pitch, "for its alternative cost"),
    (AlternativeCostKind::Spectacle, "for its spectacle cost"),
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
    /// CR 701.20a: a revealed card is shown to every player, so the log
    /// names each card of the revealed hand.
    pub(crate) fn log_revealed(&mut self, player_id: &str, cards: &[ObjectId]) {
        let player = self.player_name(player_id);
        let text = if cards.is_empty() {
            format!("{player} revealed a hand with no cards")
        } else {
            format!("{player} revealed {}", self.object_names(cards))
        };
        self.event_log.record(text);
    }

    /// CR 608.2, 608.3: the spell resolved.
    pub(crate) fn log_resolved(&mut self, object_id: ObjectId) {
        let text = format!("{} resolved", self.object_name(object_id));
        self.event_log.record(text);
    }

    /// CR 608.2b: every target of the spell is illegal, so it does not
    /// resolve.
    pub(crate) fn log_did_not_resolve(&mut self, object_id: ObjectId) {
        let text = format!(
            "{} did not resolve because all its targets are illegal",
            self.object_name(object_id)
        );
        self.event_log.record(text);
    }

    /// CR 701.23b: the search found no card.
    pub(crate) fn log_search_found_nothing(&mut self, player_id: &str) {
        let text = format!(
            "{} searched their library and found nothing",
            self.player_name(player_id)
        );
        self.event_log.record(text);
    }

    /// CR 704.5a, 704.5b, 704.5c, 104.3e: names the first reason that applies,
    /// so a player who lost at a positive life total shows why.
    pub(crate) fn log_lost_game(&mut self, player_id: &str) {
        let Some(player) = self.get_player(player_id) else {
            return;
        };
        let reasons = [
            (player.life_total <= 0, LOSS_REASON_LIFE),
            (player.drew_from_empty_library, LOSS_REASON_EMPTY_LIBRARY),
            (
                player.poison_counters >= LETHAL_POISON_COUNTERS,
                LOSS_REASON_POISON,
            ),
            (player.lost_to_effect, LOSS_REASON_EFFECT),
        ];
        let Some((_, reason)) = reasons.into_iter().find(|(applies, _)| *applies) else {
            return;
        };
        let text = format!("{} lost the game: {reason}", self.player_name(player_id));
        self.event_log.record(text);
    }

    /// CR 107.14
    pub(crate) fn log_energy_gained(&mut self, player_id: &str, amount: u32) {
        let text = format!("{} got {amount} energy", self.player_name(player_id));
        self.event_log.record(text);
    }

    /// CR 107.14
    pub(crate) fn log_energy_paid(&mut self, player_id: &str, amount: u32) {
        let text = format!("{} paid {amount} energy", self.player_name(player_id));
        self.event_log.record(text);
    }

    /// CR 122.6: counters were put on a permanent. A counter that only
    /// records a choice or a link is left out.
    pub(crate) fn log_counters_put(
        &mut self,
        object_id: ObjectId,
        counter: &CounterType,
        count: u32,
    ) {
        if counter.is_record() {
            return;
        }
        let text = format!(
            "{} got {}",
            self.object_name(object_id),
            counters_text(counter, count)
        );
        self.event_log.record(text);
    }

    /// CR 702.185a: the warped permanent was exiled, and its owner may cast
    /// it on a later turn.
    pub(crate) fn log_warp_exiled(&mut self, object_id: ObjectId, owner: &str) {
        let text = format!(
            "{} may cast {} from exile on a later turn (warp)",
            self.player_name(owner),
            self.object_name(object_id)
        );
        self.event_log.record(text);
    }

    /// CR 602.2: an activated ability was put on the stack. A triggered
    /// ability or a spell is left out here.
    pub(super) fn log_activated(&mut self, entry_id: ObjectId) {
        let Some(entry) = self.stack.entry(entry_id) else {
            return;
        };
        let StackEntryKind::Ability {
            source_id,
            description,
            triggered: false,
            ..
        } = &entry.kind
        else {
            return;
        };
        let activated = format!(
            "{} activated {}",
            self.player_name(&entry.controller),
            self.object_name(*source_id)
        );
        let text = format!(
            "{}: {description}",
            self.with_targets(activated, &entry.targets)
        );
        self.event_log.record(text);
    }

    /// CR 701.20a: the player revealed the cards and put them into their
    /// hand.
    pub(crate) fn log_revealed_and_taken(&mut self, player_id: &str, cards: &[ObjectId]) {
        if cards.is_empty() {
            return;
        }
        let text = format!(
            "{} revealed {} and put it into their hand",
            self.player_name(player_id),
            self.object_names(cards)
        );
        self.event_log.record(text);
    }

    /// CR 701.6a
    pub(super) fn log_countered(&mut self, entry_id: ObjectId) {
        let text = format!("{} was countered", self.stack_entry_name(entry_id));
        self.event_log.record(text);
    }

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
            | GameEvent::BecameTapped { .. } => None,
            GameEvent::BecameBlocked {
                attacker, blocker, ..
            } => Some(format!(
                "{} blocked {}",
                self.object_name(*blocker),
                self.object_name(*attacker)
            )),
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
                self.object_names(
                    &attackers
                        .iter()
                        .map(|(object_id, _)| *object_id)
                        .collect::<Vec<_>>()
                )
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
        let mut cast = format!(
            "{} cast {}",
            self.player_name(controller),
            self.object_name(object_id)
        );
        let paid = self
            .cast_record(object_id)
            .and_then(|record| record.alternative)
            .and_then(|kind| {
                ALTERNATIVE_COST_TEXT
                    .iter()
                    .find(|(listed, _)| *listed == kind)
            });
        if let Some((_, text)) = paid {
            cast = format!("{cast} {text}");
        }
        let targets = self
            .stack
            .entries()
            .iter()
            .rev()
            .find(|entry| {
                matches!(&entry.kind, StackEntryKind::Spell { object_id: spell } if *spell == object_id)
            })
            .map(|entry| entry.targets.as_slice())
            .unwrap_or_default();
        self.with_targets(cast, targets)
    }

    fn with_targets(&self, text: String, targets: &[SpellTarget]) -> String {
        let names: Vec<String> = targets
            .iter()
            .map(|target| match target {
                SpellTarget::Player(player_id) => self.player_name(player_id),
                SpellTarget::Object(target_id) => self.object_name(*target_id),
            })
            .collect();
        if names.is_empty() {
            text
        } else {
            format!("{text} targeting {}", name_list(&names))
        }
    }

    /// The id stands in for a player who is not in the game.
    fn player_name(&self, player_id: &str) -> String {
        self.get_player(player_id)
            .map_or(player_id, |player| player.name.as_str())
            .to_string()
    }

    fn object_names(&self, object_ids: &[ObjectId]) -> String {
        let names: Vec<String> = object_ids
            .iter()
            .map(|object_id| self.object_name(*object_id))
            .collect();
        name_list(&names)
    }

    fn object_name(&self, object_id: ObjectId) -> String {
        self.objects
            .get(&object_id)
            .map_or(UNKNOWN_OBJECT, |card| card.definition.name.as_str())
            .to_string()
    }
}

fn counters_text(counter: &CounterType, count: u32) -> String {
    let label = counter.display_label();
    if count == ONE_COUNTER {
        format!("{} counter", with_article(&label))
    } else {
        format!("{count} {label} counters")
    }
}

fn cards_text(count: usize) -> String {
    if count == ONE_CARD {
        format!("{count} card")
    } else {
        format!("{count} cards")
    }
}

fn name_list(names: &[String]) -> String {
    let separator = if names.iter().any(|name| name.contains(',')) {
        NAME_WITH_COMMA_SEPARATOR
    } else {
        NAME_SEPARATOR
    };
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{}{LAST_NAME_SEPARATOR}{last}", rest.join(separator)),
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

impl GameState {
    /// CR 732.1: a cast that turned out to be illegal was undone. The card
    /// is not named, since it may have stayed in a hidden zone.
    pub(crate) fn log_cast_undone(&mut self, player_id: &str, reason: &str) {
        let text = format!(
            "{}'s spell was not cast: {reason}",
            self.player_name(player_id)
        );
        self.event_log.record(text);
    }

    /// A counter was removed from an object, such as the time counter
    /// suspend removes each upkeep (CR 702.62a).
    pub(crate) fn log_counter_removed(
        &mut self,
        object_id: ObjectId,
        counter: &CounterType,
        remaining: u32,
    ) {
        let text = format!(
            "{} lost {} counter and has {remaining} left",
            self.object_name(object_id),
            with_article(&counter.display_label())
        );
        self.event_log.record(text);
    }
}

const WITH_OPTIONAL_COSTS: &str = "with";
const NO_TEXT: &str = "";
const TOKEN_COPY_ENTERED: &str = "A token copy of {card} entered the battlefield";

impl EventLog {
    fn amend_newest(&mut self, from: &str, text: String) {
        if let Some(entry) = self.entries.back_mut().filter(|entry| entry.text == from) {
            entry.text = text;
        }
    }
}

impl GameState {
    /// CR 601.2b: the line of the cast names the optional additional costs
    /// that were paid, such as kicker and offspring: "Bob cast Orim's Chant
    /// with kicker targeting Alice".
    pub(crate) fn log_optional_costs_paid(&mut self, object_id: ObjectId, controller: &str) {
        let labels = self.paid_optional_cost_labels(object_id);
        if labels.is_empty() {
            return;
        }
        let cast = self.describe_spell_cast(object_id, controller);
        let targets = self.with_targets(NO_TEXT.into(), self.spell_targets(object_id));
        let head = cast.strip_suffix(targets.as_str()).unwrap_or(&cast);
        let text = format!(
            "{head} {WITH_OPTIONAL_COSTS} {}{targets}",
            name_list(&labels)
        );
        self.event_log.amend_newest(&cast, text);
    }

    /// CR 707.2, 111.1: the token that entered last is a copy of
    /// `original` and has its name. The line of its entry says that it is
    /// the token: "A token copy of Thundertrap Trainer entered the
    /// battlefield".
    pub(crate) fn log_token_copy_entered(&mut self, original: ObjectId) {
        let Some(card) = self.objects.get(&original) else {
            return;
        };
        let entered = self.describe_zone_change(
            original,
            None,
            ZoneType::Battlefield,
            &card.owner,
            card.controller(),
        );
        let Some(entered) = entered else {
            return;
        };
        let text = TOKEN_COPY_ENTERED.replace(CARD_PLACEHOLDER, &self.object_name(original));
        self.event_log.amend_newest(&entered, text);
    }

    fn paid_optional_cost_labels(&self, object_id: ObjectId) -> Vec<String> {
        let Some(card) = self.objects.get(&object_id) else {
            return vec![];
        };
        let costs = &card.definition.casting.additional_costs;
        self.cast_record(object_id)
            .map(|record| {
                record
                    .optional_costs
                    .iter()
                    .filter_map(|index| costs.get(*index as usize))
                    .map(|cost| cost.label.to_lowercase())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn spell_targets(&self, object_id: ObjectId) -> &[SpellTarget] {
        self.stack
            .entries()
            .iter()
            .rev()
            .find(|entry| {
                matches!(&entry.kind, StackEntryKind::Spell { object_id: spell } if *spell == object_id)
            })
            .map(|entry| entry.targets.as_slice())
            .unwrap_or_default()
    }
}

impl GameState {
    /// CR 702.62a: the card was exiled from its owner's hand with time
    /// counters on it.
    pub(crate) fn log_suspended(
        &mut self,
        object_id: ObjectId,
        player_id: &str,
        counter: &CounterType,
        count: u32,
    ) {
        let text = format!(
            "{} suspended {} with {}",
            self.player_name(player_id),
            self.object_name(object_id),
            counters_text(counter, count)
        );
        self.event_log.record(text);
    }

    /// CR 608.2: a triggered ability resolved. The lines of what it did
    /// follow this one.
    pub(crate) fn log_ability_resolved(&mut self, source_id: ObjectId) {
        let text = format!("{}'s ability resolved", self.object_name(source_id));
        self.event_log.record(text);
    }

    /// CR 608.2b: every target of the triggered ability is illegal, so it
    /// does not resolve.
    pub(crate) fn log_ability_did_not_resolve(&mut self, source_id: ObjectId) {
        let text = format!(
            "{}'s ability did not resolve because all its targets are illegal",
            self.object_name(source_id)
        );
        self.event_log.record(text);
    }

    /// CR 609.7a: the player chose the source whose next damage the shield
    /// of `deflector` prevents.
    pub(crate) fn log_damage_source_chosen(
        &mut self,
        player_id: &str,
        source: ObjectId,
        deflector: ObjectId,
    ) {
        let text = format!(
            "{} chose {} as the source for {}",
            self.player_name(player_id),
            self.object_name(source),
            self.object_name(deflector)
        );
        self.event_log.record(text);
    }

    /// CR 615.1a: the shield of `deflector` prevented the damage.
    pub(crate) fn log_damage_prevented(
        &mut self,
        deflector: ObjectId,
        source: ObjectId,
        target: &DamageTarget,
        amount: u32,
    ) {
        let target = match target {
            DamageTarget::Player(player_id) => self.player_name(player_id),
            DamageTarget::Object(object_id) => self.object_name(*object_id),
        };
        let text = format!(
            "{} prevented {amount} damage that {} would deal to {target}",
            self.object_name(deflector),
            self.object_name(source)
        );
        self.event_log.record(text);
    }

    /// CR 103.5: the player shuffled the hand into their library to draw a
    /// new one. The cards are hidden, so the line names none of them.
    pub(crate) fn log_mulligan(&mut self, player_id: &str, mulligans: u32) {
        let text = format!(
            "{} took a mulligan ({mulligans} this game)",
            self.player_name(player_id)
        );
        self.event_log.record(text);
    }

    /// CR 103.5: the player kept the hand and put one card on the bottom
    /// of their library for each mulligan. The cards are hidden, so the
    /// line gives only their count.
    pub(crate) fn log_kept_hand(&mut self, player_id: &str, kept: usize, bottomed: usize) {
        let player = self.player_name(player_id);
        let text = if bottomed == 0 {
            format!("{player} kept a hand of {}", cards_text(kept))
        } else {
            format!(
                "{player} kept a hand of {} and put {} on the bottom of their library",
                cards_text(kept),
                cards_text(bottomed)
            )
        };
        self.event_log.record(text);
    }
}
