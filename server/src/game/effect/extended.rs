use serde::{Deserialize, Serialize};

use super::{
    for_each_target as for_each_effect_target, visit_player_spec, visit_target_spec, Condition,
    ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind, TargetSpec,
    TokenDefinition, TokenSource, Value,
};
use crate::game::card::{CardType, ObjectId, PlayerId, Supertype};
use crate::game::casting::{CastChoice, CastRequest};
use crate::game::continuous::{Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::event::{TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaType};
use crate::game::zone::ZoneType;

/// Effects that last, wait, or ask: continuous effects, delayed and
/// reflexive triggers, and the effects that the decision system answers.
/// `Effect::Extended` holds every value in a box, so the size of the
/// largest variant costs the small ones nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExtendedEffect {
    /// CR 611.2: a continuous effect made by a resolving spell or ability.
    /// CR 611.2c: the affected objects are fixed as it resolves.
    Continuous {
        target: TargetSpec,
        layer: Layer,
        modification: Modification,
        duration: Duration,
    },
    /// CR 603.7: an ability that triggers once, later.
    DelayedTrigger {
        trigger: TriggerEvent,
        filters: Vec<TriggerFilter>,
        effect: Effect,
        description: String,
    },
    /// CR 603.12: "you may pay. When you do," makes a reflexive trigger
    /// whose targets are chosen as it goes on the stack.
    MayPay {
        cost: PlayerCost,
        then: Effect,
        description: String,
    },
    /// The step of `MayPay` after the player said yes.
    PayAndTrigger {
        cost: PlayerCost,
        then: Effect,
        description: String,
    },
    /// CR 107.14: the player pays any amount of {E}. `then` reads the
    /// amount as `Value::XValue`.
    PayAnyAmountOfEnergy {
        then: Effect,
    },
    /// CR 700.2: the controller chooses between `min` and `max` modes as
    /// the effect resolves.
    ChooseModes {
        min: u32,
        max: u32,
        modes: Vec<EffectMode>,
    },
    /// CR 701.21
    Sacrifice {
        target: TargetSpec,
    },
    DamagePlayers {
        amount: Value,
        player: PlayerSpec,
    },
    ExileGraveyard {
        player: PlayerSpec,
    },
    /// Exiles the top cards of a library. With `may_cast`, the controller
    /// of the effect may cast them until end of turn.
    ExileTopOfLibrary {
        player: PlayerRef,
        count: u32,
        may_cast: bool,
    },
    /// CR 701.6
    CounterSpell {
        spell: ObjectRef,
    },
    /// The players cannot cast spells for the rest of the turn.
    PlayerCantCastSpells {
        player: PlayerSpec,
    },
    /// Creatures cannot attack for the rest of the turn.
    CreaturesCantAttack,
    /// CR 702.181a: tapped and attacking Warrior tokens that are
    /// sacrificed at the beginning of the next end step.
    Mobilize {
        count: u32,
    },
    /// CR 701.22
    Scry {
        count: Value,
        player: PlayerSpec,
    },
    /// The player reveals their hand, and the controller of the effect
    /// moves one card that matches `filters` from it to `destination`.
    ChooseFromHand {
        player: PlayerSpec,
        filters: Vec<Filter>,
        destination: ZoneType,
    },
    /// CR 702.33d: "if this spell was kicked".
    IfKicked {
        then: Effect,
        otherwise: Option<Effect>,
    },
    ExileIfManaValueAtMost {
        target: TargetSpec,
        limit: Value,
    },
    /// Acts on the permanents that are still the objects they were when
    /// the effect was made (CR 400.7).
    OnObjects {
        objects: Vec<ObjectEpoch>,
        action: ObjectAction,
    },
    /// CR 115.1: says what the target with this index can be, for the
    /// nodes after it that name the target as a player ("target
    /// opponent"). It does nothing as it resolves.
    DeclareTarget {
        index: usize,
        kinds: Vec<TargetKind>,
    },
    /// CR 608.2d: "you may" asks the controller before the effect happens.
    May {
        effect: Effect,
        description: String,
    },
    /// CR 707.2: create a token that is a copy of each permanent `selector`
    /// matches.
    CreateTokenCopies {
        selector: Selector,
    },
    /// CR 701.27a, 712.14a: exile the permanent and return it to the
    /// battlefield with its back face up.
    ExileAndReturnTransformed {
        target: TargetSpec,
    },
    /// CR 603.12: "When you do" makes a reflexive trigger. An intervening
    /// "if" checks its condition as the trigger resolves too.
    Reflexive {
        effect: Effect,
        condition: Option<Condition>,
        description: String,
    },
    /// Exile every card in every graveyard that has one of `colors`.
    ExileCardsFromGraveyards {
        colors: Vec<Color>,
    },
    /// Destroy every permanent with one of `card_types` whose mana value is
    /// at most `max_mana_value`.
    DestroyEach {
        card_types: Vec<CardType>,
        max_mana_value: Value,
    },
    /// Each opponent keeps one permanent of each named type and sacrifices
    /// the rest of their nonland permanents.
    EachOpponentChoosesAndSacrificesRest,
    /// CR 701.9a, 121.1: discard cards, then draw cards, and optionally
    /// create a token for each nonland card discarded this way.
    DiscardThenDraw {
        discard: u32,
        draw: u32,
        token: Option<TokenDefinition>,
    },
    /// Karn's +1: the target noncreature artifact becomes an artifact
    /// creature with power and toughness equal to its mana value until the
    /// controller's next turn.
    AnimateArtifact {
        target: TargetSpec,
    },
    /// Karn's -2: reveal an artifact card from the sideboard or take a
    /// face-up artifact card from exile.
    WishForArtifact,
    /// Ugin's -11: search any number of matching cards into exile and let
    /// the controller cast them without paying mana costs this turn.
    SearchLibraryForFreeCast {
        filter: LibraryFilter,
    },
    /// Destroys each nonland permanent whose mana value equals the number
    /// of counters on the source.
    DestroyNonlandWithManaValueOfSourceCounters {
        counter: CounterType,
    },
    /// CR 700.4: choose one land of each basic land type, then destroy them.
    DestroyOneBasicLandOfEachType,
    /// Devourer of Destiny's first-upkeep trigger: look at the top four,
    /// keep one on top, exile the rest.
    DevourerUpkeep,
    /// The Stone Brain: choose a name, then search the target opponent's
    /// graveyard, hand and library for up to four cards with that name.
    ExileNamedCards {
        player: PlayerSpec,
    },
    /// Disruptor Flute: choose a card name as it enters.
    ChooseCardName {
        purpose: NameChoicePurpose,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectMode {
    pub label: String,
    pub effect: Effect,
}

/// A cost that a player pays as an effect resolves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerCost {
    /// CR 107.14
    Energy(u32),
    /// CR 119.4
    Life(u32),
}

/// A permanent at one stay on the battlefield.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectEpoch {
    pub object_id: ObjectId,
    pub zone_timestamp: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectAction {
    Sacrifice,
    ReturnToHand,
}

/// A player that an effect names without targeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerRef {
    Spec(PlayerSpec),
    /// The player of the event that triggered the ability, such as the
    /// player who was dealt damage. `bind_event_subjects` replaces it.
    EventPlayer,
    /// CR 506.2: the player that the source of the ability attacks.
    DefendingPlayer,
    Bound(PlayerId),
}

/// An object that an effect names without targeting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectRef {
    Spec(TargetSpec),
    /// The object of the event that triggered the ability, such as the
    /// spell that was cast. `bind_event_subjects` replaces it.
    EventObject,
    Bound(ObjectId),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtendedValue {
    Times {
        factor: u32,
        value: Box<Value>,
    },
    /// CR 702.146a (converge): the number of colors of mana spent to cast
    /// the source.
    ColorsOfManaSpent,
    /// The number of `counter` counters on the source of the effect.
    CountersOnSource(CounterType),
    /// The power of the creature tapped to pay the most recent cost of the
    /// source's activated ability.
    PowerOfTappedCostCreature,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtendedFilter {
    Not(Box<Filter>),
    /// CR 105.2: the object has one or more colors.
    Colored,
    Supertype(Supertype),
    CardType(CardType),
    /// CR 506.4: an attacking creature.
    Attacking,
    /// A permanent with a mana ability that could add this type of mana.
    ProducesMana(ManaType),
    /// A mana value no greater than the X of the spell. `bind_x` replaces
    /// it as the spell is cast.
    ManaValueAtMostX,
    /// CR 111.1: a token.
    Token,
    /// A permanent that entered the battlefield this turn and has stayed
    /// there since.
    EnteredThisTurn,
    /// CR 109.5: an object other than the source of the effect.
    OtherThanSource,
    /// At least one of the filters matches.
    AnyOf(Vec<Filter>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtendedCondition {
    Not(Box<Condition>),
    GainedLifeThisTurn,
    HandEmpty,
    /// CR 702.131c: the player has the city's blessing.
    HasCityBlessing,
    /// CR 109.5: `selector` matches a permanent other than the source.
    ControlPermanentOtherThanSource {
        selector: super::Selector,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExtendedTargetKind {
    /// CR 102.3: a player other than the controller of the spell or ability.
    Opponent,
    CardInGraveyard,
    /// A target of `kind` that also matches the controller and the filters.
    Restricted {
        kind: Box<TargetKind>,
        controller: ControllerFilter,
        filters: Vec<Filter>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExtendedAnswer {
    /// Pays the chosen amount of {E} and resolves `then` with X set to it.
    PayEnergy {
        then: Box<Effect>,
    },
    MoveChosen {
        destination: ZoneType,
    },
    /// CR 701.22a: puts the chosen cards on the bottom of their library.
    PutOnBottom,
    /// CR 601.2: one choice of a spell that is being cast.
    Cast {
        request: Box<CastRequest>,
        choice: CastChoice,
    },
    /// Resolve a discard-then-draw effect after the chosen cards leave the
    /// hand.
    DiscardThenDraw {
        discard: u32,
        draw: u32,
        token: Option<Box<TokenDefinition>>,
    },
    /// One opponent's sequence of "choose one of each type, sacrifice the
    /// rest" choices.
    TypeCull {
        opponent: PlayerId,
        remaining_opponents: Vec<PlayerId>,
        kept: Vec<ObjectId>,
        stage: usize,
    },
    WishForArtifact,
    DevourerKeep {
        cards: Vec<ObjectId>,
        player: PlayerId,
    },
    ChooseBasicLands {
        types: Vec<String>,
    },
    NameChoice {
        purpose: NameChoicePurpose,
        names: Vec<String>,
    },
    StoneBrainExile {
        player: PlayerId,
    },
}

/// Which ability the chosen card name belongs to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NameChoicePurpose {
    StoneBrain { player: PlayerId },
    DisruptorFlute,
}

impl ExtendedEffect {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Continuous { .. } => "Continuous",
            Self::DelayedTrigger { .. } => "DelayedTrigger",
            Self::MayPay { .. } => "MayPay",
            Self::PayAndTrigger { .. } => "PayAndTrigger",
            Self::PayAnyAmountOfEnergy { .. } => "PayAnyAmountOfEnergy",
            Self::ChooseModes { .. } => "ChooseModes",
            Self::Sacrifice { .. } => "Sacrifice",
            Self::DamagePlayers { .. } => "DamagePlayers",
            Self::ExileGraveyard { .. } => "ExileGraveyard",
            Self::ExileTopOfLibrary { .. } => "ExileTopOfLibrary",
            Self::CounterSpell { .. } => "CounterSpell",
            Self::PlayerCantCastSpells { .. } => "PlayerCantCastSpells",
            Self::CreaturesCantAttack => "CreaturesCantAttack",
            Self::Mobilize { .. } => "Mobilize",
            Self::Scry { .. } => "Scry",
            Self::ChooseFromHand { .. } => "ChooseFromHand",
            Self::IfKicked { .. } => "IfKicked",
            Self::ExileIfManaValueAtMost { .. } => "ExileIfManaValueAtMost",
            Self::OnObjects { .. } => "OnObjects",
            Self::DeclareTarget { .. } => "DeclareTarget",
            Self::May { .. } => "May",
            Self::CreateTokenCopies { .. } => "CreateTokenCopies",
            Self::ExileAndReturnTransformed { .. } => "ExileAndReturnTransformed",
            Self::Reflexive { .. } => "Reflexive",
            Self::ExileCardsFromGraveyards { .. } => "ExileCardsFromGraveyards",
            Self::DestroyEach { .. } => "DestroyEach",
            Self::EachOpponentChoosesAndSacrificesRest => "EachOpponentChoosesAndSacrificesRest",
            Self::DiscardThenDraw { .. } => "DiscardThenDraw",
            Self::AnimateArtifact { .. } => "AnimateArtifact",
            Self::WishForArtifact => "WishForArtifact",
            Self::SearchLibraryForFreeCast { .. } => "SearchLibraryForFreeCast",
            Self::DestroyNonlandWithManaValueOfSourceCounters { .. } => {
                "DestroyNonlandWithManaValueOfSourceCounters"
            }
            Self::DestroyOneBasicLandOfEachType => "DestroyOneBasicLandOfEachType",
            Self::DevourerUpkeep => "DevourerUpkeep",
            Self::ExileNamedCards { .. } => "ExileNamedCards",
            Self::ChooseCardName { .. } => "ChooseCardName",
        }
    }
}

impl From<ExtendedEffect> for Effect {
    fn from(effect: ExtendedEffect) -> Self {
        Self::Extended(Box::new(effect))
    }
}

/// CR 115.1: the targets of an extended effect. A delayed or reflexive
/// trigger chooses its targets when it goes on the stack, so the effect it
/// holds names none here.
pub(super) fn for_each_target(
    effect: &ExtendedEffect,
    visit: &mut impl FnMut(usize, &[TargetKind]),
) {
    match effect {
        ExtendedEffect::Continuous { target, .. }
        | ExtendedEffect::Sacrifice { target }
        | ExtendedEffect::ExileIfManaValueAtMost { target, .. } => visit_target_spec(target, visit),
        ExtendedEffect::DamagePlayers { player, .. }
        | ExtendedEffect::ExileGraveyard { player }
        | ExtendedEffect::PlayerCantCastSpells { player }
        | ExtendedEffect::Scry { player, .. }
        | ExtendedEffect::ChooseFromHand { player, .. } => visit_player_spec(player, visit),
        ExtendedEffect::ExileTopOfLibrary { player, .. } => {
            if let PlayerRef::Spec(spec) = player {
                visit_player_spec(spec, visit);
            }
        }
        ExtendedEffect::CounterSpell { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                visit_target_spec(spec, visit);
            }
        }
        ExtendedEffect::DeclareTarget { index, kinds } => visit(*index, kinds),
        ExtendedEffect::May { effect, .. } => for_each_effect_target(effect, visit),
        ExtendedEffect::ExileAndReturnTransformed { target } => visit_target_spec(target, visit),
        ExtendedEffect::AnimateArtifact { target } => visit_target_spec(target, visit),
        ExtendedEffect::ExileNamedCards { player } => visit_player_spec(player, visit),
        ExtendedEffect::PayAnyAmountOfEnergy { then } => for_each_effect_target(then, visit),
        ExtendedEffect::ChooseModes { modes, .. } => {
            for mode in modes {
                for_each_effect_target(&mode.effect, visit);
            }
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            for_each_effect_target(then, visit);
            if let Some(child) = otherwise {
                for_each_effect_target(child, visit);
            }
        }
        ExtendedEffect::DelayedTrigger { .. }
        | ExtendedEffect::MayPay { .. }
        | ExtendedEffect::PayAndTrigger { .. }
        | ExtendedEffect::CreaturesCantAttack
        | ExtendedEffect::Mobilize { .. }
        | ExtendedEffect::CreateTokenCopies { .. }
        | ExtendedEffect::Reflexive { .. }
        | ExtendedEffect::ExileCardsFromGraveyards { .. }
        | ExtendedEffect::DestroyEach { .. }
        | ExtendedEffect::EachOpponentChoosesAndSacrificesRest
        | ExtendedEffect::DiscardThenDraw { .. }
        | ExtendedEffect::OnObjects { .. }
        | ExtendedEffect::WishForArtifact
        | ExtendedEffect::SearchLibraryForFreeCast { .. }
        | ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { .. }
        | ExtendedEffect::DestroyOneBasicLandOfEachType
        | ExtendedEffect::DevourerUpkeep
        | ExtendedEffect::ChooseCardName { .. } => {}
    }
}

/// One place in an effect that names a target by index.
pub enum TargetSlot<'a> {
    Object {
        index: &'a mut usize,
        kinds: &'a mut Vec<TargetKind>,
    },
    Player {
        index: &'a mut usize,
    },
}

/// CR 700.2: moves every target index of `effect` up by `offset`, so the
/// modes of one spell can share one list of targets.
pub fn shift_target_indices(effect: &mut Effect, offset: usize) {
    for_each_target_slot(effect, &mut |slot| match slot {
        TargetSlot::Object { index, .. } | TargetSlot::Player { index } => *index += offset,
    });
}

/// CR 107.3: writes the value of X into the target restrictions that read
/// it, so a target is checked against the X that was paid.
pub fn bind_x(effect: &mut Effect, x: u32) {
    for_each_target_slot(effect, &mut |slot| {
        if let TargetSlot::Object { kinds, .. } = slot {
            bind_x_in_kinds(kinds, x);
        }
    });
}

/// CR 107.3: `bind_x` for the kinds of one target.
pub fn bind_x_in_kinds(kinds: &mut [TargetKind], x: u32) {
    for kind in kinds {
        bind_x_in_kind(kind, x);
    }
}

fn bind_x_in_kind(kind: &mut TargetKind, x: u32) {
    let TargetKind::Extended(ExtendedTargetKind::Restricted { kind, filters, .. }) = kind else {
        return;
    };
    bind_x_in_kind(kind, x);
    for filter in filters {
        if *filter == Filter::Extended(ExtendedFilter::ManaValueAtMostX) {
            *filter = Filter::ManaValueLessOrEqual(x);
        }
    }
}

/// CR 603.2: gives the effect of a triggered ability the object and the
/// player of the event that triggered it.
pub fn bind_event_subjects(effect: &mut Effect, object: Option<ObjectId>, player: Option<&str>) {
    match effect {
        Effect::Sequence(children) => {
            for child in children {
                bind_event_subjects(child, object, player);
            }
        }
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            bind_event_subjects(then_effect, object, player);
            if let Some(child) = else_effect {
                bind_event_subjects(child, object, player);
            }
        }
        Effect::Extended(extended) => match extended.as_mut() {
            ExtendedEffect::CounterSpell { spell } => {
                if let (ObjectRef::EventObject, Some(object_id)) = (&*spell, object) {
                    *spell = ObjectRef::Bound(object_id);
                }
            }
            ExtendedEffect::ExileTopOfLibrary {
                player: subject, ..
            } => {
                if let (PlayerRef::EventPlayer, Some(player_id)) = (&*subject, player) {
                    *subject = PlayerRef::Bound(player_id.to_string());
                }
            }
            _ => {}
        },
        _ => {}
    }
}

fn for_each_target_slot(effect: &mut Effect, visit: &mut impl FnMut(TargetSlot<'_>)) {
    match effect {
        Effect::DealDamage { target, .. }
        | Effect::Destroy { target }
        | Effect::Exile { target }
        | Effect::Bounce { target }
        | Effect::Tap { target }
        | Effect::Untap { target }
        | Effect::Counter { target }
        | Effect::AddCounters { target, .. }
        | Effect::RemoveCounters { target, .. }
        | Effect::ModifyPowerToughness { target, .. } => target_slot(target, visit),
        Effect::GainLife { player, .. }
        | Effect::LoseLife { player, .. }
        | Effect::DrawCards { player, .. }
        | Effect::Discard { player, .. }
        | Effect::Mill { player, .. }
        | Effect::AddMana { player, .. }
        | Effect::GainEnergy { player, .. }
        | Effect::Scry { player, .. }
        | Effect::Surveil { player, .. }
        | Effect::CreateTokenAttacking { player, .. }
        | Effect::Amass { player, .. } => player_slot(player, visit),
        Effect::CreateToken { token, player, .. } => {
            if let TokenSource::CopyOf(target) = token {
                target_slot(target, visit);
            }
            player_slot(player, visit);
        }
        Effect::Sequence(effects)
        | Effect::Choose {
            options: effects, ..
        } => {
            for child in effects {
                for_each_target_slot(child, visit);
            }
        }
        Effect::ForEach { effect, .. } => for_each_target_slot(effect, visit),
        Effect::Conditional {
            then_effect,
            else_effect,
            ..
        } => {
            for_each_target_slot(then_effect, visit);
            if let Some(child) = else_effect {
                for_each_target_slot(child, visit);
            }
        }
        Effect::SearchLibrary { .. }
        | Effect::SearchStep(_)
        | Effect::LookStep(_)
        | Effect::ActivateStep(_)
        | Effect::ActivateChosen { .. }
        | Effect::SearchPlace { .. }
        | Effect::FinishLook(_)
        | Effect::SetTapped { .. }
        | Effect::SetAttacking { .. }
        | Effect::AddAttacker { .. }
        | Effect::Imprint { .. }
        | Effect::ImprintChoose { .. }
        | Effect::ImprintChosen { .. }
        | Effect::ReturnImprinted
        | Effect::AmassChosen { .. }
        | Effect::Custom { .. } => {}
        Effect::Extended(extended) => extended_target_slots(extended, visit),
    }
}

fn extended_target_slots(effect: &mut ExtendedEffect, visit: &mut impl FnMut(TargetSlot<'_>)) {
    match effect {
        ExtendedEffect::Continuous { target, .. }
        | ExtendedEffect::Sacrifice { target }
        | ExtendedEffect::ExileIfManaValueAtMost { target, .. } => target_slot(target, visit),
        ExtendedEffect::DamagePlayers { player, .. }
        | ExtendedEffect::ExileGraveyard { player }
        | ExtendedEffect::PlayerCantCastSpells { player }
        | ExtendedEffect::Scry { player, .. }
        | ExtendedEffect::ChooseFromHand { player, .. } => player_slot(player, visit),
        ExtendedEffect::ExileTopOfLibrary { player, .. } => {
            if let PlayerRef::Spec(spec) = player {
                player_slot(spec, visit);
            }
        }
        ExtendedEffect::CounterSpell { spell } => {
            if let ObjectRef::Spec(spec) = spell {
                target_slot(spec, visit);
            }
        }
        ExtendedEffect::DeclareTarget { index, kinds } => {
            visit(TargetSlot::Object { index, kinds });
        }
        ExtendedEffect::May { effect, .. } => for_each_target_slot(effect, visit),
        ExtendedEffect::ExileAndReturnTransformed { target } => target_slot(target, visit),
        ExtendedEffect::AnimateArtifact { target } => target_slot(target, visit),
        ExtendedEffect::ExileNamedCards { player } => player_slot(player, visit),
        ExtendedEffect::PayAnyAmountOfEnergy { then } => for_each_target_slot(then, visit),
        ExtendedEffect::ChooseModes { modes, .. } => {
            for mode in modes {
                for_each_target_slot(&mut mode.effect, visit);
            }
        }
        ExtendedEffect::IfKicked { then, otherwise } => {
            for_each_target_slot(then, visit);
            if let Some(child) = otherwise {
                for_each_target_slot(child, visit);
            }
        }
        ExtendedEffect::DelayedTrigger { .. }
        | ExtendedEffect::MayPay { .. }
        | ExtendedEffect::PayAndTrigger { .. }
        | ExtendedEffect::CreaturesCantAttack
        | ExtendedEffect::Mobilize { .. }
        | ExtendedEffect::CreateTokenCopies { .. }
        | ExtendedEffect::Reflexive { .. }
        | ExtendedEffect::ExileCardsFromGraveyards { .. }
        | ExtendedEffect::DestroyEach { .. }
        | ExtendedEffect::EachOpponentChoosesAndSacrificesRest
        | ExtendedEffect::DiscardThenDraw { .. }
        | ExtendedEffect::OnObjects { .. }
        | ExtendedEffect::WishForArtifact
        | ExtendedEffect::SearchLibraryForFreeCast { .. }
        | ExtendedEffect::DestroyNonlandWithManaValueOfSourceCounters { .. }
        | ExtendedEffect::DestroyOneBasicLandOfEachType
        | ExtendedEffect::DevourerUpkeep
        | ExtendedEffect::ChooseCardName { .. } => {}
    }
}

fn target_slot(spec: &mut TargetSpec, visit: &mut impl FnMut(TargetSlot<'_>)) {
    if let TargetSpec::Chosen { index, valid_kinds } = spec {
        visit(TargetSlot::Object {
            index,
            kinds: valid_kinds,
        });
    }
}

fn player_slot(spec: &mut PlayerSpec, visit: &mut impl FnMut(TargetSlot<'_>)) {
    if let PlayerSpec::TargetPlayer(index) = spec {
        visit(TargetSlot::Player { index });
    }
}

#[cfg(test)]
mod tests;
