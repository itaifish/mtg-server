use serde::{Deserialize, Serialize};

use super::allosaurus::{AllosaurusEffect, AllosaurusStep};
use super::belcher::{BelcherEffect, BelcherStep};
use super::blink::BlinkEffect;
use super::burn::{BurnEffect, BurnStep};
use super::combo::ComboEffect;
use super::control::ControlEffect;
use super::domain::DomainEffect;
use super::eldrazi::EldraziEffect;
use super::entry::EntryEffect;
use super::esper::EsperEffect;
use super::living_end::LivingEndEffect;
use super::ponza::PonzaEffect;
use super::ramp::RampEffect;
use super::reanimator::ReanimatorEffect;
use super::supplemental::SupplementalEffect;
use super::tempo::TempoEffect;
use super::toolbox::{deserialize_toolbox_step, ToolboxEffect, ToolboxStep};
use super::valakut::ValakutEffect;
use super::{
    Condition, ControllerFilter, Effect, Filter, LibraryFilter, PlayerSpec, Selector, TargetKind,
    TargetSpec, TokenDefinition, Value,
};
use crate::game::card::{CardType, ObjectId, PlayerId, Supertype};
use crate::game::casting::{AlternativeCostKind, CastChoice, CastRequest};
use crate::game::continuous::{AffectedFilter, Duration, Layer, Modification};
use crate::game::counter::CounterType;
use crate::game::event::{CopyException, TriggerEvent, TriggerFilter};
use crate::game::mana::{Color, ManaCost, ManaType};
use crate::game::stack::SpellTarget;
use crate::game::state::Continuation;
use crate::game::zone::ZoneType;

mod relation;
mod targets;

pub use relation::{target_relations, TargetController};
pub(super) use targets::for_each_target;
pub use targets::target_requirements_as_cast;
pub use targets::{bind_event_subjects, bind_x, bind_x_in_kinds, shift_target_indices};

/// Effects that last, wait, or ask: continuous effects, delayed and
/// reflexive triggers, and the effects that the decision system answers.
/// `Effect::Extended` holds every value in a box, so the size of the
/// largest variant costs the small ones nothing.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
    /// amount as `Value::X`.
    PayAnyAmountOfEnergy {
        then: Effect,
    },
    /// CR 700.2: the controller chooses between `min` and `max` modes. At
    /// the top of a triggered ability the modes are chosen as the ability
    /// is put on the stack (CR 700.2b); anywhere else, as the effect
    /// resolves.
    ChooseModes {
        min: u32,
        max: u32,
        modes: Vec<EffectMode>,
        #[serde(default)]
        raised_max: Option<RaisedModeMax>,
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
    /// CR 701.6: counters a spell, or an ability on the stack.
    CounterSpell {
        spell: ObjectRef,
    },
    /// CR 614.1a: a countered spell is exiled instead of going to its
    /// owner's graveyard.
    CounterSpellExiling {
        spell: ObjectRef,
    },
    /// CR 701.7: exile target card from a graveyard, then apply the part
    /// that matches what the card was.
    ExileGraveyardCard {
        target: TargetSpec,
        life_if_creature: u32,
        draw_if_noncreature: u32,
    },
    /// CR 700.2: Drown in the Loch's two modes, chosen by the target.
    DrownInTheLoch {
        target: TargetSpec,
    },
    /// CR 701.20: the owner puts the target spell on the top or bottom of
    /// their library.
    PutSpellOnLibrary {
        target: TargetSpec,
    },
    /// Internal: the answer to `PutSpellOnLibrary`.
    PutObjectOnLibrary {
        object_id: ObjectId,
        bottom: bool,
    },
    /// CR 611.2: continuous power and toughness changes based on X.
    ModifyPowerToughnessByX {
        target: TargetSpec,
        power_per_x: i32,
        toughness_per_x: i32,
    },
    /// CR 611.2: a continuous effect over every permanent that matches
    /// `affected`, lasting until the controller's next turn.
    ContinuousUntilNextTurn {
        affected: AffectedFilter,
        layer: Layer,
        modification: Modification,
    },
    /// The player has no maximum hand size.
    NoMaximumHandSize {
        player: PlayerSpec,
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
    /// "Return this card from your graveyard to your hand." It does nothing
    /// when the source is no longer in `from` (CR 400.7).
    ReturnSourceToHand {
        from: ZoneType,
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
    /// CR 701.19a: "Regenerate target permanent."
    Regenerate {
        target: TargetSpec,
    },
    /// CR 701.3a: attaches the source to the target, such as an equip
    /// ability (CR 702.6a).
    Attach {
        target: TargetSpec,
    },
    /// "You may cast that card this turn": the controller may cast the
    /// target card from their graveyard until end of turn.
    MayCastFromGraveyard {
        target: TargetSpec,
    },
    /// CR 702.56a: copies the spell `spell` this many times, with the
    /// targets and X it was cast with (CR 707.10). The controller may
    /// choose new targets for each copy (CR 707.10c).
    CopySpell {
        spell: ObjectId,
        copies: u32,
        targets: Vec<SpellTarget>,
        x: u32,
    },
    /// CR 702.21a, 118.12a: counters the spell or ability unless its
    /// controller pays `cost`.
    CounterUnlessPays {
        entry: ObjectRef,
        cost: ManaCost,
    },
    /// The step of `CounterUnlessPays` after the player said yes: pays
    /// `cost`, or counters `entry` when the mana is not there.
    PayOrCounter {
        player: PlayerId,
        cost: ManaCost,
        entry: ObjectId,
    },
    /// "Look at the top card of target player's library."
    LookAtTopOfLibrary {
        player: PlayerSpec,
    },
    Supplemental(SupplementalEffect),
    Control(ControlEffect),
    Tempo(TempoEffect),
    Blink(BlinkEffect),
    Combo(ComboEffect),
    Ramp(RampEffect),
    LivingEnd(LivingEndEffect),
    Entry(EntryEffect),
    Reanimator(ReanimatorEffect),
    Domain(DomainEffect),
    Toolbox(ToolboxEffect),
    Esper(EsperEffect),
    Ponza(PonzaEffect),
    Allosaurus(AllosaurusEffect),
    Belcher(BelcherEffect),
    Valakut(ValakutEffect),
    Burn(BurnEffect),
    Eldrazi(EldraziEffect),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectMode {
    pub label: String,
    pub effect: Effect,
}

/// "Choose one. If [condition], choose one or more instead.": the most
/// modes that can be chosen while `condition` holds as the modes are
/// chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaisedModeMax {
    pub condition: Condition,
    pub max: u32,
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
    /// CR 702.185a: exile the permanent. Its owner may cast it from exile
    /// after this turn.
    Warp,
    Exile,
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
    /// How many cards the controller's hand is short of this many, or 0.
    CardsInHandBelow(u32),
    /// The number of card types among cards in the controller's graveyard.
    CardTypesInGraveyard,
    /// The number of opponents of the controller who lost life this turn.
    OpponentsWhoLostLifeThisTurn,
    /// `amount` if the source was cast for an alternative cost of `kind`,
    /// and 0 otherwise, such as the time counters of impending
    /// (CR 702.176a).
    IfCastFor {
        kind: AlternativeCostKind,
        amount: u32,
    },
    /// CR 702.66a: the number of instant and sorcery cards exiled to pay
    /// the source's delve cost.
    InstantsAndSorceriesExiledWithSource,
    /// Half the controller's library, rounded up.
    LibrarySizeHalfRoundedUp,
    /// The instant and sorcery spells the controller has cast this turn.
    InstantsAndSorceriesCastThisTurn,
    /// `from_hand` if the source spell was cast from its owner's hand, and
    /// `otherwise` if it was cast from another zone or is a copy.
    ByCastZone {
        from_hand: u32,
        otherwise: u32,
    },
    /// The number of cards in the controller's hand.
    CardsInHand,
    /// CR 207.2c (domain): the number of basic land types among lands the
    /// controller controls.
    Domain,
    /// CR 107.3: the total mana value of the cards exiled from the hand to
    /// pay the source's alternative cost, such as a green card with mana
    /// value X.
    ManaValueOfExiledCostCards,
    /// CR 120.2b: the total noncombat damage dealt this turn to the
    /// opponents of the controller.
    NoncombatDamageToOpponentsThisTurn,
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
    /// CR 506.4: a blocking creature.
    Blocking,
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
    /// CR 603.4: an object other than the one the triggering event was
    /// about. The ability binds it to `OtherThan` as it triggers.
    OtherThanEventObject,
    /// CR 400.7: an object other than this permanent at this stay on the
    /// battlefield.
    OtherThan(ObjectEpoch),
    /// At least one of the filters matches.
    AnyOf(Vec<Filter>),
    /// CR 113.7, 603: a triggered ability on the stack. No card matches
    /// it. In a `Restricted` target kind it makes the target a triggered
    /// ability in place of the inner kind.
    TriggeredAbility,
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
        selector: Selector,
    },
    /// `selector` matches at least `count` permanents, such as metalcraft's
    /// "three or more artifacts" (CR 207.2c).
    ControlsAtLeast {
        selector: Selector,
        count: u32,
    },
    /// `selector` matches at most `count` permanents.
    ControlsAtMost {
        selector: Selector,
        count: u32,
    },
    /// The player has fewer than this many cards in hand.
    HandSizeLessThan(u32),
    /// At least this many card types among cards in the player's
    /// graveyard, such as delirium's four (CR 207.2c).
    CardTypesInGraveyardAtLeast(u32),
    /// Revolt (CR 207.2c): a permanent left the battlefield under the
    /// player's control this turn.
    PermanentLeftBattlefieldThisTurn,
    /// CR 716.2a: the source Class has this level.
    ClassLevelIs(u32),
    /// CR 500: it is the turn of the player.
    DuringYourTurn,
    /// CR 305.1: the player played a land this turn.
    PlayedLandThisTurn,
    /// CR 105.4, 614.12: the color chosen as the source entered.
    SourceChoseColor(Color),
    /// CR 602.5, 400.7: it is the turn of the player, and the source is
    /// the object that entered exile with this zone timestamp.
    YourTurnWhileSourceExiledAt(u64),
    /// CR 122.1: the source has at least one of these counters.
    SourceHasCounter(CounterType),
    /// Landfall (CR 207.2c): a land entered the battlefield under the
    /// player's control this turn.
    LandEnteredThisTurn,
    /// Threshold (CR 207.2c): at least this many cards in the player's
    /// graveyard.
    CardsInGraveyardAtLeast(u32),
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
    /// CR 115.1: a target of `kind` that `player` controls, such as
    /// "target creature that player controls".
    ControlledBy {
        kind: Box<TargetKind>,
        player: TargetController,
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
    /// CR 701.20a: the player reveals the chosen card and puts it into
    /// their hand.
    TakeRevealed,
    /// CR 701.20a: moves the chosen card of a revealed hand. Every card of
    /// `revealed` shows with the decision, the ones it cannot choose too.
    MoveChosenFromRevealed {
        destination: ZoneType,
        revealed: Vec<ObjectId>,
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
    /// One question of "choose a land of each basic land type". The first
    /// of `types` is the type being asked about.
    ChooseBasicLands {
        types: Vec<String>,
        #[serde(default)]
        chosen: Vec<ObjectId>,
    },
    NameChoice {
        purpose: NameChoicePurpose,
        names: Vec<String>,
    },
    StoneBrainExile {
        player: PlayerId,
    },
    /// CR 707.10c: the target the copy of a spell gets.
    CopyTargets {
        copy_id: ObjectId,
    },
    /// CR 701.21a: the permanents that go into the first pile.
    LilianaPiles {
        target: PlayerId,
    },
    /// CR 701.21a: the pile the target player sacrifices.
    LilianaPile {
        target: PlayerId,
        pile_a: Vec<ObjectEpoch>,
        pile_b: Vec<ObjectEpoch>,
    },
    /// "Lose N life unless you discard a card": the mode the opponent
    /// chose.
    LoseLifeUnlessDiscard {
        player: PlayerId,
        amount: u32,
        gain: u32,
        controller: PlayerId,
        remaining: Vec<PlayerId>,
    },
    /// CR 614.1c, 614.12: "As this permanent enters, choose a number." The
    /// object enters with `tapped` once the number is chosen, then `then`
    /// resumes the effect that put it onto the battlefield.
    NumberAsEnters {
        object_id: ObjectId,
        tapped: bool,
        then: Option<Box<Continuation>>,
    },
    /// CR 614.1c, 105.4: "As this permanent enters, choose a color." The
    /// object enters with `tapped` once the color is chosen, then `then`
    /// resumes the effect that put it onto the battlefield.
    ColorAsEnters {
        object_id: ObjectId,
        tapped: bool,
        then: Option<Box<Continuation>>,
    },
    /// CR 614.1c, 205.3m: "As this permanent enters, choose a creature
    /// type", one of `options`. The object enters with `tapped` once the
    /// type is chosen, then `then` resumes.
    CreatureTypeAsEnters {
        object_id: ObjectId,
        options: Vec<String>,
        tapped: bool,
        then: Option<Box<Continuation>>,
    },
    /// CR 707.2, 614.12: the land the entering permanent copies, one of
    /// `options`, or none. It enters tapped as a copy. As itself it enters
    /// tapped only when `tapped` is set, then `then` resumes.
    CopyAsEnters {
        object_id: ObjectId,
        options: Vec<ObjectId>,
        extra_subtypes: Vec<String>,
        #[serde(default)]
        tapped: bool,
        then: Option<Box<Continuation>>,
        /// CR 707.9b: a creature copy, with the values it keeps.
        #[serde(default)]
        except: Option<CopyException>,
    },
    /// CR 601.2c: the next target of the copy of `card_id` that is being
    /// cast. `targets` holds the targets chosen before it.
    CopyCastTarget {
        card_id: ObjectId,
        targets: Vec<SpellTarget>,
    },
    /// CR 601.2c: the next target of the exiled card `card_id` that is
    /// being cast without paying its mana cost. `targets` holds the
    /// targets chosen before it.
    FreeCastTarget {
        card_id: ObjectId,
        targets: Vec<SpellTarget>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mana_value_below: Option<u32>,
    },
    /// CR 601.2c: the next target of the copy of `card` that is being
    /// cast for its mana cost. `targets` holds the targets chosen before
    /// it.
    PaidCopyCastTarget {
        card: ObjectEpoch,
        targets: Vec<SpellTarget>,
    },
    /// The chosen targets of a divided damage effect.
    DividedDamage {
        amount: u32,
    },
    /// The chosen cards go from the hand to the bottom of the library.
    BottomFromHand,
    /// The chosen objects go to the toolbox effect that asked.
    Toolbox(#[serde(deserialize_with = "deserialize_toolbox_step")] ToolboxStep),
    /// The chosen objects go to the Allosaurus Combo effect that asked.
    Allosaurus(AllosaurusStep),
    Belcher(BelcherStep),
    Burn(BurnStep),
    /// The card the opponent discards.
    DiscardPlayerCard {
        player: PlayerId,
        amount: u32,
        gain: u32,
        controller: PlayerId,
        remaining: Vec<PlayerId>,
    },
    /// `action` happens to the chosen permanent of `candidates`.
    OnChosenPermanent {
        action: ObjectAction,
        candidates: Vec<ObjectEpoch>,
    },
}

/// Which ability the chosen card name belongs to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NameChoicePurpose {
    StoneBrain {
        player: PlayerId,
    },
    /// CR 614.1c, 614.12: "As this permanent enters, choose a card name."
    /// The object enters with `tapped` once the name is chosen, then
    /// `then` resumes the effect that put it onto the battlefield.
    AsEnters {
        object_id: ObjectId,
        tapped: bool,
        then: Option<Box<Continuation>>,
    },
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
            Self::CounterSpellExiling { .. } => "CounterSpellExiling",
            Self::ExileGraveyardCard { .. } => "ExileGraveyardCard",
            Self::DrownInTheLoch { .. } => "DrownInTheLoch",
            Self::PutSpellOnLibrary { .. } => "PutSpellOnLibrary",
            Self::PutObjectOnLibrary { .. } => "PutObjectOnLibrary",
            Self::ModifyPowerToughnessByX { .. } => "ModifyPowerToughnessByX",
            Self::ContinuousUntilNextTurn { .. } => "ContinuousUntilNextTurn",
            Self::NoMaximumHandSize { .. } => "NoMaximumHandSize",
            Self::PlayerCantCastSpells { .. } => "PlayerCantCastSpells",
            Self::CreaturesCantAttack => "CreaturesCantAttack",
            Self::Mobilize { .. } => "Mobilize",
            Self::Scry { .. } => "Scry",
            Self::ChooseFromHand { .. } => "ChooseFromHand",
            Self::IfKicked { .. } => "IfKicked",
            Self::ReturnSourceToHand { .. } => "ReturnSourceToHand",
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
            Self::Regenerate { .. } => "Regenerate",
            Self::Attach { .. } => "Attach",
            Self::MayCastFromGraveyard { .. } => "MayCastFromGraveyard",
            Self::CopySpell { .. } => "CopySpell",
            Self::CounterUnlessPays { .. } => "CounterUnlessPays",
            Self::PayOrCounter { .. } => "PayOrCounter",
            Self::LookAtTopOfLibrary { .. } => "LookAtTopOfLibrary",
            Self::Supplemental(effect) => effect.name(),
            Self::Control(effect) => effect.name(),
            Self::Tempo(effect) => effect.name(),
            Self::Blink(effect) => effect.name(),
            Self::Combo(effect) => effect.name(),
            Self::Ramp(effect) => effect.name(),
            Self::LivingEnd(effect) => effect.name(),
            Self::Entry(effect) => effect.name(),
            Self::Reanimator(effect) => effect.name(),
            Self::Domain(effect) => effect.name(),
            Self::Toolbox(effect) => effect.name(),
            Self::Esper(effect) => effect.name(),
            Self::Ponza(effect) => effect.name(),
            Self::Allosaurus(effect) => effect.name(),
            Self::Belcher(effect) => effect.name(),
            Self::Valakut(effect) => effect.name(),
            Self::Burn(effect) => effect.name(),
            Self::Eldrazi(effect) => effect.name(),
        }
    }
}

impl From<ExtendedEffect> for Effect {
    fn from(effect: ExtendedEffect) -> Self {
        Self::Extended(Box::new(effect))
    }
}

#[cfg(test)]
mod tests;
