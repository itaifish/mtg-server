use serde::{Deserialize, Serialize};

use super::ability::AbilityCost;
use super::card::{ObjectId, PlayerId};
use super::counter::CounterType;
use super::effect::{Condition, Effect, Filter, Value};
use super::mana::ManaType;
use super::phases_and_steps::Phase;
use super::state::AttackTarget;
use super::zone::ZoneType;

mod bind_epoch;
mod collect;
mod filter;
mod matching;
mod query;
mod spent_mana;

pub use collect::collect_triggers;
pub(crate) use filter::check_filter;
pub(crate) use filter::name_attacked_player;
#[cfg(test)]
pub use filter::trigger_matches;

#[cfg(test)]
pub use matching::card_matches_filters;
pub(crate) use matching::effective_matches_filters;
pub use matching::object_matches_filters;
pub use matching::object_matches_filters_from;
#[cfg(test)]
pub use query::FILTERED_PLAYERS;

/// Something that happened in the game and that abilities can trigger on.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GameEvent {
    ZoneChange {
        object_id: ObjectId,
        /// `None` for an object that was in no zone, such as a token that is
        /// being created.
        from: Option<ZoneType>,
        to: ZoneType,
        owner: PlayerId,
        controller: PlayerId,
    },
    DamageDealt {
        source_id: ObjectId,
        target: DamageTarget,
        amount: u32,
        is_combat: bool,
    },
    LifeGained {
        player_id: PlayerId,
        amount: u32,
    },
    LifeLost {
        player_id: PlayerId,
        amount: u32,
    },
    CardDrawn {
        player_id: PlayerId,
    },
    ManaAdded {
        player_id: PlayerId,
        mana_type: ManaType,
        amount: u32,
    },
    SpellCast {
        object_id: ObjectId,
        controller: PlayerId,
    },
    PhaseStarted {
        phase: Phase,
        active_player: PlayerId,
    },
    /// CR 508.1: one or more creatures are declared as attackers.
    Attacking {
        player_id: PlayerId,
        attackers: Vec<(ObjectId, AttackTarget)>,
    },
    /// CR 714.2b: lore counters were put on a Saga.
    LoreCountersAdded {
        object_id: ObjectId,
        before: u32,
        after: u32,
    },
    /// CR 115.1, 702.21a: a permanent became the target of the spell or
    /// ability `entry_id` on the stack.
    BecameTarget {
        object_id: ObjectId,
        entry_id: ObjectId,
        controller: PlayerId,
    },
    /// CR 701.21a: `controller` sacrificed the permanent.
    Sacrificed {
        object_id: ObjectId,
        controller: PlayerId,
    },
    /// CR 122.6: one or more `counter` counters were put on a permanent.
    CountersPut {
        object_id: ObjectId,
        counter: CounterType,
    },
    /// CR 110.5b: a permanent entered the battlefield tapped.
    EnteredTapped {
        object_id: ObjectId,
        controller: PlayerId,
    },
    /// CR 701.26a: an untapped permanent became tapped.
    BecameTapped {
        object_id: ObjectId,
        controller: PlayerId,
    },
    /// CR 509.3c: `attacker` became blocked by the creature `blocker`,
    /// which `controller` controls.
    BecameBlocked {
        attacker: ObjectId,
        blocker: ObjectId,
        controller: PlayerId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DamageTarget {
    Player(PlayerId),
    Object(ObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerEvent {
    EntersZone {
        zone: ZoneType,
    },
    LeavesZone {
        zone: ZoneType,
    },
    /// CR 700.4: "dies" is a transition from the battlefield to a graveyard.
    ZoneTransition {
        from: ZoneType,
        to: ZoneType,
    },
    DamageDealt,
    LifeGained,
    LifeLost,
    CardDrawn,
    ManaAdded,
    SpellCast,
    PhaseStarted {
        phase: Phase,
    },
    /// CR 508.1m: "whenever you attack".
    Attacks,
    /// CR 714.2b: the chapter ability with this number triggers when the
    /// lore counters on the Saga go from fewer than it to at least it.
    Chapter(u32),
    /// CR 702.21a: the source became the target of a spell or ability.
    BecomesTarget,
    /// CR 701.21a: "whenever you sacrifice a permanent".
    Sacrifices,
    /// CR 122.6: "whenever one or more [counter] counters are put on this
    /// permanent".
    CountersPutOnSource(CounterType),
    /// "Whenever a permanent enters tapped".
    EntersTapped,
    /// CR 603.2e: "whenever this permanent becomes tapped".
    BecomesTapped,
    /// CR 509.3c: "whenever this creature becomes blocked by a creature".
    /// The object of the event is the blocking creature.
    BecomesBlocked,
}

/// Narrows which events match a trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerFilter {
    ObjectMatches(Vec<Filter>),
    ControlledBy(TriggerPlayerRef),
    /// The object of the event is the source of the ability ("when this
    /// enters").
    IsSelf,
    PlayerIs(TriggerPlayerRef),
    IsCombatDamage,
    DamageTargetIsPlayer,
    Not(Box<TriggerFilter>),
    /// CR 603.4: the ability triggers only if the condition is true, and
    /// does nothing if it is false as the ability resolves.
    InterveningIf(Condition),
    /// CR 508.1m: "whenever this creature attacks".
    SourceAttacks,
    /// "Whenever one or more": the ability triggers once for the events of
    /// one step, such as one deal of combat damage (CR 510.2).
    OncePerStep,
    /// CR 603.2: the ability triggers once for all matching events of the
    /// current action, such as several creatures dying at once.
    OncePerBatch,
    /// The ability triggers only once each turn.
    OncePerTurn,
    /// CR 603.10a: the object of the event was not a creature as it left
    /// the battlefield, such as the land face of a modal double-faced card
    /// that is a creature card in the hand.
    LeftBattlefieldAsNoncreature,
    /// CR 603.4, 702.175a: "if its offspring cost was paid". The source
    /// entered from the stack, and an optional additional cost was paid to
    /// cast it.
    OptionalCostPaid,
    /// The source was revealed from its owner's opening hand.
    SourceRevealedFromOpeningHand,
    /// The active player's first upkeep is starting.
    FirstUpkeep,
    /// The spell that was cast has a mana value equal to the number of
    /// these counters on the source.
    SpellManaValueEqualsSourceCounters(CounterType),
    /// At least one of the filters matches.
    AnyOf(Vec<TriggerFilter>),
    /// Every filter matches.
    AllOf(Vec<TriggerFilter>),
    /// CR 601.2h: no mana was spent to cast the spell.
    NoManaSpent,
    /// CR 702.33d, 702.33f: the spell was cast with the optional
    /// additional cost at this index, such as one kicker of a card with two.
    CastWithOptionalCost(u32),
    /// CR 108.3: the owner of the object of the event, such as "a card is
    /// put into your graveyard".
    OwnedBy(TriggerPlayerRef),
    /// "While this permanent has a [counter] on it".
    SourceHasCounter(CounterType),
    /// CR 508.1: "attacks for the first time each turn". The source was
    /// declared as an attacker once this turn.
    SourceFirstAttackThisTurn,
    /// "Whenever you cast your second spell each turn": the spell is this
    /// number among the spells its controller has cast this turn.
    SpellNumberThisTurn(u32),
    /// The source attacks the controller of this ability or a planeswalker
    /// that controller controls. An effect that gives the ability to the
    /// creatures of every player names the controller of the effect with
    /// `AttacksPlayerOrTheirPlaneswalker` as it resolves.
    AttacksYouOrYourPlaneswalker,
    /// The source attacks this player or a planeswalker this player
    /// controls.
    AttacksPlayerOrTheirPlaneswalker(PlayerId),
    /// The damage went to a player or a planeswalker.
    DamageTargetIsPlayerOrPlaneswalker,
    /// CR 120.1: the damage was dealt to the source of the ability ("whenever
    /// this creature is dealt damage").
    DamageTargetIsSelf,
    /// CR 102.3: the damage was dealt to an opponent of the controller of
    /// the ability.
    DamageTargetIsOpponent,
    /// The card drawn is this number among the cards the player has drawn
    /// this turn.
    DrawnCardNumberThisTurn(u32),
    /// CR 504.1: an opponent's draw outside the first card they draw in
    /// each of their draw steps.
    DrawExceptFirstInDrawStep,
    /// CR 603.6: the object of the event moved out of this zone.
    FromZone(ZoneType),
}

/// A player, relative to the controller of the ability's source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerPlayerRef {
    You,
    Opponent,
    Any,
}

/// CR 603.3: an ability that triggered and waits to go on the stack.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingTrigger {
    pub source_id: ObjectId,
    pub controller: PlayerId,
    pub effect: Effect,
    pub needs_targets: bool,
    #[serde(default)]
    pub target_optional: bool,
    pub description: String,
}

/// CR 614.1a: how a replacement effect changes an event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventModification {
    Prevent,
    /// CR 614.1d
    EntersTapped,
    /// CR 614.1c
    EntersWith {
        counter: CounterType,
        count: u32,
    },
    /// CR 614.1c: "enters with X counters", where the count is read as the
    /// permanent enters. `Value::X` is the X the spell was cast with.
    EntersWithValue {
        counter: CounterType,
        count: Value,
    },
    EntersTappedUnless(Condition),
    /// CR 614.1c: "As this permanent enters, choose a card name."
    ChooseCardName,
    /// CR 614.1c: "As this permanent enters, choose a number."
    ChooseNumber,
    /// CR 614.1c, 105.4: "As this permanent enters, choose a color."
    ChooseColor,
    /// CR 614.1c, 205.3m: "As this permanent enters, choose a creature
    /// type."
    ChooseCreatureType,
    /// CR 614.12a: the affected player may pay `cost` before the permanent
    /// enters. If the player does not pay, `fallback` applies.
    ChooseOrElse {
        cost: Vec<AbilityCost>,
        fallback: Box<EventModification>,
    },
    RedirectToZone(ZoneType),
    ReplaceWith(Box<Effect>),
    /// CR 707.2, 614.1c: "You may have this land enter tapped as a copy of
    /// any land [in `from`]", with `extra_subtypes` added to the copy.
    EntersAsCopy {
        from: ZoneType,
        extra_subtypes: Vec<String>,
    },
    /// CR 707.2, 614.1c: "You may have this creature enter as a copy of any
    /// creature card [in `from`], except [`except`]. When you do, exile
    /// that card."
    EntersAsCreatureCopy {
        from: ZoneType,
        except: CopyException,
    },
}

/// CR 707.9b: the values a copy takes from the entering card instead of the
/// card it copies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopyException {
    pub name: String,
    pub power: i32,
    pub toughness: i32,
    pub extra_subtypes: Vec<String>,
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_collect;
#[cfg(test)]
mod tests_filters;
#[cfg(test)]
mod tests_zone_change;
