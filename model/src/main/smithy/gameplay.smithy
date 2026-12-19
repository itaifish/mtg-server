$version: "2.0"

namespace com.mtg.server

use smithy.framework#ValidationException

// --- Gameplay Operations ---
@readonly
@http(method: "GET", uri: "/games/{gameId}")
operation GetGameState {
    input: GetGameStateInput
    output: GetGameStateOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        ServerError
    ]
}

@input
structure GetGameStateInput {
    @required
    @httpLabel
    gameId: String

    /// Without a token the response holds public information only.
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    /// The actionCount of the state the client already holds. When a started
    /// game is still at this count, the response sets notModified and leaves
    /// out the state.
    @httpQuery("knownActionCount")
    knownActionCount: Integer
}

@output
structure GetGameStateOutput {
    @required
    gameId: String

    @required
    format: GameFormat

    @required
    status: GameStatus

    @required
    players: PlayerList

    @required
    turnNumber: Integer

    @required
    actionCount: Integer

    /// The player who currently has priority (whose action we're waiting on).
    priorityPlayerId: String

    /// The active player (whose turn it is).
    activePlayerId: String

    /// The player who gets to choose play order (only during CHOOSING_PLAY_ORDER).
    playOrderChooserId: String

    /// Permanents on the battlefield (visible to all).
    battlefield: PermanentList

    /// The hand of the player who holds the request's player token. Absent
    /// when the request carries no token.
    hand: CardInfoList

    /// Each player's graveyard (public zone, visible to all).
    graveyards: PlayerZoneMap

    /// Exile zone (public, visible to all).
    exile: CardInfoList

    /// Command zone (public, visible to all).
    command: CardInfoList

    /// Stack: spells and abilities waiting to resolve.
    stack: StackEntryList

    /// Current phase/step.
    @required
    phase: GamePhase

    /// Lands played this turn by the active player.
    @required
    landsPlayedThisTurn: Integer

    /// Current combat state, if in combat.
    combat: CombatInfo

    /// A pending decision. Only the player who must answer receives it.
    pendingDecision: PendingDecisionInfo

    /// The player who must answer the pending decision, and its kind. Every
    /// viewer receives it, so a player can see that the game waits on the
    /// opponent. It holds none of the choices.
    awaitingDecision: AwaitingDecisionInfo

    /// The latest game events, oldest first. Every viewer gets the same
    /// list, so an entry never names a card in a hidden zone.
    @required
    recentEvents: GameLogEntryList

    /// True when the game is still at the request's knownActionCount. The
    /// client keeps the state it holds: players and recentEvents are empty
    /// and every optional member is absent. The clock is still refreshed, so
    /// the display keeps counting while the action count stands still.
    notModified: Boolean

    /// Present when the game was created with a time bank.
    clock: GameClockInfo

    /// How the server passes priority for the player who holds the
    /// request's player token. Absent when the request carries no token.
    autoPass: AutoPassModeEnum
}

/// CR 104.3a has a player lose by conceding. A player whose time bank runs
/// out loses the same way, on the next request that reads or changes the
/// game.
structure GameClockInfo {
    /// The time each player had left when the server built this response.
    @required
    players: PlayerClockList

    /// The player whose time is running: the one who must answer a pending
    /// decision, declare blockers, or act with priority. Absent while the
    /// game waits on nobody.
    runningPlayerId: String

    /// The player who lost because their time ran out.
    timedOutPlayerId: String
}

structure PlayerClockInfo {
    @required
    playerId: String

    @required
    remainingMillis: Long
}

list PlayerClockList {
    member: PlayerClockInfo
}

/// The time each player gets for the whole game.
enum TimeBank {
    TEN_MINUTES
    TWENTY_FIVE_MINUTES
    FIFTY_MINUTES
}

structure GameLogEntry {
    /// Grows by one with each new entry, so a client can tell entries apart.
    @required
    sequence: Long

    @required
    text: String
}

list GameLogEntryList {
    member: GameLogEntry
}

structure PendingDecisionInfo {
    @required
    playerId: String

    @required
    prompt: String

    @required
    decision: Decision

    /// The name of the card or token whose spell or ability asks. Absent
    /// when no object asks, such as a mulligan or a discard at cleanup.
    sourceName: String
}

structure AwaitingDecisionInfo {
    @required
    playerId: String

    @required
    kind: DecisionKind
}

/// The member of Decision that the pending decision is.
enum DecisionKind {
    YES_NO
    CHOOSE_OBJECTS
    CHOOSE_NUMBER
    CHOOSE_MODE
    ORDER_OBJECTS
}

/// The answer shape the deciding player must send in MakeChoiceAction.
union Decision {
    yesNo: YesNoDecision
    chooseObjects: ChooseObjectsDecision
    chooseNumber: ChooseNumberDecision
    chooseMode: ChooseModeDecision
    orderObjects: OrderObjectsDecision
}

structure YesNoDecision {}

structure ChooseObjectsDecision {
    @required
    min: Integer

    @required
    max: Integer

    /// Players and objects in any zone that the answer may name.
    @required
    legalTargets: TargetList

    /// Card details for the legal objects the decider may see. Objects in a
    /// hidden zone appear here only when revealHidden is true, and the whole
    /// decision is only sent to the deciding player.
    @required
    cards: CardInfoList

    @required
    revealHidden: Boolean

    @required
    allowRepeats: Boolean
}

structure ChooseNumberDecision {
    @required
    min: Integer

    @required
    max: Integer
}

structure ChooseModeDecision {
    @required
    min: Integer

    @required
    max: Integer

    @required
    options: DecisionModeList
}

structure DecisionModeOption {
    @required
    label: String
}

list DecisionModeList {
    member: DecisionModeOption
}

structure OrderObjectsDecision {
    @required
    objectIds: ObjectIdList

    @required
    cards: CardInfoList
}

list CardInfoList {
    member: CardInfo
}

structure CardInfo {
    @required
    objectId: Long

    @required
    name: String

    /// Scryfall oracle ID: used to look up card images from S3.
    @required
    oracleId: String

    @required
    cardTypes: StringList

    /// Mana cost symbols in CR 107.4 notation (e.g., ["{1}", "{W}"]).
    manaCost: StringList

    @required
    manaValue: Integer

    /// CR 604.3: the power of a card with a power, after the abilities
    /// that define it in every zone.
    effectivePower: Integer

    /// CR 604.3: the toughness of a card with a toughness, after the
    /// abilities that define it in every zone.
    effectiveToughness: Integer

    /// CR 122.1: the counters on a card outside the battlefield, such as
    /// the time counters on a suspended card in exile (CR 702.62b). Absent
    /// when the card has none.
    counters: CounterList
}

list PermanentList {
    member: PermanentInfo
}

structure PermanentInfo {
    @required
    objectId: Long

    @required
    name: String

    @required
    oracleId: String

    @required
    controller: String

    @required
    owner: String

    @required
    cardTypes: StringList

    @required
    subtypes: StringList

    power: Integer

    toughness: Integer

    /// Effective power after counters.
    effectivePower: Integer

    /// Effective toughness after counters.
    effectiveToughness: Integer

    @required
    tapped: Boolean

    @required
    summoningSick: Boolean

    @required
    damageMarked: Integer

    @required
    counters: CounterList

    /// CR 306.5c: the loyalty counters on a planeswalker.
    loyalty: Integer

    @required
    keywords: StringList

    /// CR 105.2: the colors of the permanent after continuous effects, in
    /// white, blue, black, red, green order. Empty for a colorless
    /// permanent. A token has its colors here and no card text to read
    /// them from.
    colors: CardColorList

    /// CR 708.5: the card a face-down permanent is. Set only in the view
    /// of the player who controls the permanent.
    faceDownCard: CardInfo
}

list StringList {
    member: String
}

structure CounterInfo {
    /// The counter in the server's internal form. Prefer kind and label.
    @required
    counterType: String

    @required
    count: Integer

    /// CR 122.1: what sort of counter this is.
    @required
    kind: CounterKind

    /// The counter as a player reads it: "+1/+1", "flying", "charge", the
    /// recorded choice itself for CHOSEN_COLOR, CHOSEN_NAME and
    /// CHOSEN_NUMBER, such as "Red", or "exiled card" for LINKED_CARD.
    @required
    label: String

    /// For POWER_TOUGHNESS: the change to power that one counter gives
    /// (CR 122.1a).
    powerDelta: Integer

    /// For POWER_TOUGHNESS: the change to toughness that one counter gives
    /// (CR 122.1a).
    toughnessDelta: Integer

    /// For CHOSEN_COLOR: the color chosen for the permanent (CR 105.4).
    chosenColor: CardColor
}

/// CR 122.1: the sorts of counter. CHOSEN_COLOR, CHOSEN_NAME and
/// CHOSEN_NUMBER record a choice made for the permanent, and LINKED_CARD
/// links the permanent to a card it exiled. Those four are not counters a
/// card names, and a client may leave LINKED_CARD out of what it shows.
enum CounterKind {
    POWER_TOUGHNESS
    KEYWORD
    SHIELD
    STUN
    LOYALTY
    DEFENSE
    FINALITY
    NAMED
    CHOSEN_COLOR
    CHOSEN_NAME
    CHOSEN_NUMBER
    LINKED_CARD
}

list CounterList {
    member: CounterInfo
}

/// Submit a game action.
@http(method: "POST", uri: "/games/{gameId}/actions")
operation SubmitAction {
    input: SubmitActionInput
    output: SubmitActionOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure SubmitActionInput {
    @required
    @httpLabel
    gameId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    @required
    action: ActionInput

    /// If true, the player retains priority after the action instead of
    /// automatically passing. Defaults to false (auto-pass). CR 117.3c
    holdPriority: Boolean

    /// The game's actionCount the client last saw. When present and the game
    /// has moved on, the action is rejected with IllegalActionError so the
    /// client can refresh instead of acting on a state the player never saw.
    expectedActionCount: Integer
}

union ActionInput {
    passPriority: PassPriorityAction
    playLand: PlayLandAction
    castSpell: CastSpellAction
    activateManaAbility: ActivateManaAbilityAction
    activateAbility: ActivateAbilityAction
    declareAttackers: DeclareAttackersAction
    declareBlockers: DeclareBlockersAction
    chooseFirstPlayer: ChooseFirstPlayerAction
    keepHand: KeepHandAction
    mulligan: MulliganAction
    revealOpeningHand: RevealOpeningHandAction
    concede: ConcedeAction
    setAutoPass: SetAutoPassAction
    makeChoice: MakeChoiceAction
}

structure SetAutoPassAction {
    @required
    mode: AutoPassModeEnum

    /// For UNTIL_PHASE: which phase to stop at.
    stopAtPhase: GamePhase
}

/// UNTIL_STACK_EMPTY, UNTIL_END_OF_TURN and UNTIL_MY_NEXT_TURN also stop when
/// the player has a decision to make, when another player puts a new spell or
/// ability on the stack, and when creatures attack the player.
enum AutoPassModeEnum {
    NONE

    UNTIL_PHASE

    UNTIL_STACK_OR_TURN

    /// Passes until the stack is empty.
    UNTIL_STACK_EMPTY

    /// Passes until the turn ends.
    UNTIL_END_OF_TURN

    /// Passes until the next turn of the player begins.
    UNTIL_MY_NEXT_TURN
}

structure PassPriorityAction {}

structure PlayLandAction {
    @required
    objectId: Long
}

/// CR 601: Cast a spell from hand, paying its mana cost.
structure CastSpellAction {
    @required
    objectId: Long

    /// How each mana symbol in the cost is being paid. An empty list pays
    /// the cost from the mana pool.
    @required
    manaPayment: ManaPaymentList

    /// CR 601.2c: Targets chosen for the spell.
    targets: TargetList

    /// CR 601.2b: Modal choices (e.g., "choose one" / "choose two").
    modeChoices: IntegerList

    /// CR 107.3a: the announced X. The mana paid for each {X} must match it.
    /// When it is absent, X is the mana paid for {X}, and a payment with no
    /// mana on {X} makes the server ask for X.
    x: AnnouncedX

    /// CR 601.2b, 118.9: the cost the card is cast for. When it is absent
    /// and the card can be cast for more than one cost now, the server asks
    /// which cost to pay. A card with no cost of this kind is refused.
    castWay: CastWayEnum

    /// CR 601.2b: the optional additional costs the player pays, by the
    /// index in the legal action's optionalCosts. The payment covers the
    /// total cost with them. An empty list pays none of them. When it is
    /// absent and the card has an optional additional cost that can be paid,
    /// the server asks which ones to pay and pays the total cost from the
    /// mana pool.
    optionalCosts: IntegerList
}

/// The mana cost, or one of the alternative costs a card can have.
enum CastWayEnum {
    /// The mana cost.
    NORMAL

    /// CR 702.109
    DASH

    /// CR 702.138
    ESCAPE

    /// CR 702.74
    EVOKE

    /// CR 702.185
    WARP

    /// CR 118.9: permanents sacrificed in place of the mana cost.
    SACRIFICE

    /// CR 702.103
    BESTOW

    /// CR 702.34
    FLASHBACK

    /// CR 702.176
    IMPENDING

    /// CR 118.9: a card exiled from the hand in place of the mana cost.
    PITCH

    /// CR 702.137: the spectacle cost, which can be paid if an opponent
    /// lost life this turn.
    SPECTACLE
}

/// No game makes 1000 mana, so no X is larger.
@range(min: 0, max: 1000)
integer AnnouncedX

list ManaPaymentList {
    member: SymbolPaymentEntry
}

/// How a single mana symbol is being paid.
structure SymbolPaymentEntry {
    /// The mana types from the pool used to pay this symbol.
    @required
    paidWith: ManaTypeList
}

list ManaTypeList {
    member: ManaTypeEnum
}

enum ManaTypeEnum {
    WHITE
    BLUE
    BLACK
    RED
    GREEN
    COLORLESS
}

/// A target for a spell or ability.
union SpellTarget {
    player: PlayerTarget
    object: ObjectTarget
}

structure PlayerTarget {
    @required
    playerId: String
}

structure ObjectTarget {
    @required
    objectId: Long
}

list TargetList {
    member: SpellTarget
}

list IntegerList {
    member: Integer
}

/// Activate a mana ability on a permanent.
structure ActivateManaAbilityAction {
    @required
    objectId: Long

    @required
    abilityIndex: Integer

    /// For a mana ability with a cost that sacrifices a permanent the
    /// player chooses (CR 602.2b, 601.2h): the permanent to sacrifice, one
    /// of the sacrificeCandidates of the legal action. When absent, the
    /// server picks one: a tapped permanent first, then the oldest.
    chosenPermanent: Long

    /// The object whose spell or ability this mana is for (CR 605.3a), such
    /// as the Food a player activates with mana from Gilded Goose. The
    /// mana ability never sacrifices this object, and the action is refused
    /// when no other permanent can pay the cost.
    payingFor: Long
}

/// CR 602: Activate an ability that is not a mana ability. The ability goes
/// on the stack. CR 606: a loyalty ability is activated the same way.
/// A cost that names another object, such as "Sacrifice a creature", is
/// answered through a pending decision before the ability goes on the stack.
structure ActivateAbilityAction {
    /// The object with the ability. It can be in a zone other than the
    /// battlefield, such as a card in a graveyard.
    @required
    objectId: Long

    /// The abilityIndex of an ACTIVATE_ABILITY legal action.
    @required
    abilityIndex: Integer

    /// CR 602.2b: Targets chosen for the ability.
    targets: TargetList

    /// How each mana symbol in the cost is being paid. Absent for a cost
    /// with no mana.
    manaPayment: ManaPaymentList
}

/// CR 508: Declare which creatures are attacking and what they're attacking.
structure DeclareAttackersAction {
    @required
    attackers: AttackerList
}

list AttackerList {
    member: AttackerEntry
}

structure AttackerEntry {
    @required
    objectId: Long

    /// CR 506.2: The defending player. A creature that attacks a
    /// planeswalker names the player who controls it.
    /// TODO: support attacking battles
    @required
    targetPlayerId: String

    /// CR 508.1b: The planeswalker being attacked. Absent for a creature
    /// that attacks the player.
    targetPlaneswalkerId: Long
}

/// CR 509: Declare which creatures are blocking and what they're blocking.
structure DeclareBlockersAction {
    @required
    blockers: BlockerList
}

list BlockerList {
    member: BlockerEntry
}

structure BlockerEntry {
    @required
    objectId: Long

    /// The attacker being blocked.
    @required
    blockingId: Long
}

/// CR 103.1: The chosen player picks who goes first.
structure ChooseFirstPlayerAction {
    @required
    firstPlayerId: String
}

/// Keep the current hand. During mulligan phase, if the player has mulliganed
/// N times, they must put N cards from hand on the bottom of their library.
structure KeepHandAction {
    /// Object IDs of cards to put on the bottom (required if mulligan count > 0).
    cardsToBottom: ObjectIdList
}

/// Mulligan: shuffle hand back into library and draw 7 new cards.
structure MulliganAction {}

/// Reveal a card from the opening hand for an ability such as Devourer of
/// Destiny. It must happen before the player's first upkeep.
structure RevealOpeningHandAction {
    @required
    objectId: Long
}

structure ConcedeAction {}

/// Respond to a pending decision. Exactly one member is set, matching the
/// kind of the pending decision.
union MakeChoiceAction {
    yesNo: YesNoAnswer
    chooseObjects: ChooseObjectsAnswer
    chooseNumber: ChooseNumberAnswer
    chooseMode: ChooseModeAnswer
    orderObjects: OrderObjectsAnswer
}

structure YesNoAnswer {
    @required
    value: Boolean
}

structure ChooseObjectsAnswer {
    @required
    targets: TargetList
}

structure ChooseNumberAnswer {
    @required
    value: Integer
}

structure ChooseModeAnswer {
    @required
    indices: IntegerList
}

structure OrderObjectsAnswer {
    @required
    objectIds: ObjectIdList
}

list ObjectIdList {
    member: Long
}

@output
structure SubmitActionOutput {
    @required
    gameId: String

    @required
    actionCount: Integer

    @required
    status: GameStatus
}

/// Get the legal actions for a player.
@readonly
@http(method: "GET", uri: "/games/{gameId}/legal-actions")
operation GetLegalActions {
    input: GetLegalActionsInput
    output: GetLegalActionsOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        ServerError
    ]
}

@input
structure GetLegalActionsInput {
    @required
    @httpLabel
    gameId: String

    @required
    @httpQuery("playerId")
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    /// The actionCount of the legal actions the client already holds. When a
    /// started game is still at this count, the response sets notModified
    /// and leaves out the actions.
    @httpQuery("knownActionCount")
    knownActionCount: Integer
}

@output
structure GetLegalActionsOutput {
    @required
    gameId: String

    @required
    actions: LegalActionList

    /// The game's actionCount when these actions were computed.
    @required
    actionCount: Integer

    /// The pending decision, present only when this player must answer it.
    pendingDecision: PendingDecisionInfo

    /// True when the game is still at the request's knownActionCount. The
    /// client keeps the actions and the decision it holds: actions is empty
    /// and pendingDecision is absent.
    notModified: Boolean
}

list LegalActionList {
    member: LegalAction
}

structure LegalAction {
    @required
    actionType: LegalActionType

    /// The card or permanent that the action uses. For REVEAL_OPENING_HAND
    /// it is a card of the opening hand that the player may reveal, or
    /// begin the game with on the battlefield, before the first turn
    /// (CR 103.6). A client sends it back in revealOpeningHand.
    objectId: Long

    /// For ACTIVATE_MANA_ABILITY and ACTIVATE_ABILITY: the index to send
    /// back in the action. It counts every activated ability the object has
    /// in the zone it is in, including the ones that are not legal right now.
    abilityIndex: Integer

    /// For CAST_SPELL and ACTIVATE_ABILITY: target requirements, one entry
    /// per required target. Empty for a modal spell: a client sends the
    /// targets of the chosen modes in printed order, or sends none and the
    /// server asks for them with a decision (CR 601.2c). For a card with
    /// bestow, these are the targets of the card cast as a creature, and
    /// bestowTarget has the target of the bestowed spell.
    targetRequirements: TargetRequirementList

    /// For CAST_SPELL and ACTIVATE_ABILITY: the fewest targets the player
    /// must choose, for "up to N targets" and "one or two targets" (CR
    /// 601.2c). The action accepts the first fewestTargets
    /// requirements up to all of them, each target different (CR 115.3).
    /// Absent when every requirement needs a target.
    fewestTargets: Integer

    /// For CAST_SPELL: present when the card can be cast now with bestow
    /// (CR 702.103a). The bestowed spell is an Aura spell with this one
    /// target. A client that casts the card with bestow sends one of
    /// legalTargets as the only target of the action, and chooses the
    /// bestow cost when the server asks which cost to pay. Absent when the
    /// card has no bestow cost that can be paid now or no creature can be
    /// the target.
    bestowTarget: TargetRequirement

    /// For CAST_SPELL and ACTIVATE_ABILITY: mana cost symbols in CR 107.4
    /// notation (e.g., ["{1}", "{R}"]). CR 118.7: for CAST_SPELL, a generic
    /// symbol that a cost reduction lowers to nothing is left out next to
    /// other symbols, and a cost reduced to nothing is ["{0}"]. A payment
    /// may leave such a symbol out, or give it an entry with no mana.
    manaCost: StringList

    /// For CAST_SPELL: one entry for each alternative cost the card can be
    /// cast for now (CR 118.9), such as bestow, dash, escape, flashback or
    /// spectacle.
    /// A client that casts the card for one of them sends its castWay with
    /// the action. Absent when the card has no alternative cost it can be
    /// cast for now.
    alternativeCosts: AlternativeCostList

    /// For CAST_SPELL: one entry for each optional additional cost of the
    /// card (CR 118.8, 601.2b), such as kicker or offspring. A client sends
    /// the indexes of the ones the player pays in optionalCosts with the
    /// action. Absent when the card has none.
    optionalCosts: OptionalCostList

    /// For CAST_SPELL: the costs that only some legal targets give
    /// (CR 601.2f). The spell costs manaCost with any other targets. Absent
    /// when every choice of targets pays manaCost.
    targetCosts: TargetCostList

    /// For ACTIVATE_ABILITY: every cost of the ability other than mana, in
    /// printed order.
    costs: AbilityCostList

    /// For DECLARE_ATTACKERS: every player and planeswalker that a creature
    /// can attack (CR 508.1b).
    attackTargets: AttackTargetList

    /// For DECLARE_ATTACKERS: every creature that the player can declare as
    /// an attacker now (CR 508.1a). Summoning sickness, defender and effects
    /// that stop a creature from attacking keep a creature off this list, so
    /// a client declares attackers from this list.
    attackers: ObjectIdList

    /// For DECLARE_BLOCKERS: one entry for each attacking creature that
    /// attacks this player, with every creature that may legally block it
    /// (CR 509.1a, 509.1b). The server accepts a block only from this
    /// list.
    blockOptions: BlockOptionList

    /// For ACTIVATE_MANA_ABILITY: mana that will be produced.
    manaProduced: ManaPoolInfo

    /// For ACTIVATE_MANA_ABILITY: every permanent the player may sacrifice
    /// to pay the costs (CR 602.2b, 601.2h). A client sends one of them
    /// back as chosenPermanent. Absent when no cost sacrifices a permanent
    /// the player chooses.
    sacrificeCandidates: ObjectIdList

    /// Human-readable description of the action. For
    /// ACTIVATE_MANA_ABILITY, what the ability does besides adding mana,
    /// such as "This land deals 1 damage to you", and absent when it only
    /// adds mana.
    description: String
}

list BlockOptionList {
    member: BlockOption
}

/// CR 509.1a, 509.1b: the creatures that may block one attacker.
structure BlockOption {
    @required
    attackerId: Long

    /// Each untapped creature of the player that can block the attacker.
    /// Empty when none can.
    @required
    blockerIds: ObjectIdList

    /// CR 702.111b, 509.1b: the fewest creatures that can block the
    /// attacker together, such as 2 for menace. The attacker is blocked
    /// by none of them or by at least this many.
    @required
    minimumBlockers: Integer
}

list TargetCostList {
    member: TargetCost
}

/// CR 601.2f: what a spell costs when at least one of its chosen targets is
/// in targets. "This spell costs {2} less to cast if it targets a blue
/// spell" lists the blue spells here.
structure TargetCost {
    @required
    targets: TargetList

    /// Mana cost symbols in CR 107.4 notation. CR 118.7: a generic symbol
    /// that the targets reduce to nothing is left out next to other
    /// symbols, and a cost reduced to nothing is ["{0}"]. A payment may
    /// leave such a symbol out, or give it an entry with no mana.
    @required
    manaCost: StringList
}

list AlternativeCostList {
    member: AlternativeCost
}

/// CR 118.9: a cost a spell can be cast for in place of its mana cost.
structure AlternativeCost {
    @required
    castWay: CastWayEnum

    /// CR 601.2f: the total cost in CR 107.4 notation, with X as zero,
    /// after the cost increases and reductions that apply now. Empty when
    /// the cost has no mana, such as a card exiled from the hand.
    @required
    manaCost: StringList

    /// The parts of the cost that are not mana, such as "Exile a white
    /// card from your hand". Absent when the cost is only mana.
    description: String
}

list OptionalCostList {
    member: OptionalCost
}

/// CR 118.8: a cost the player may pay on top of the cost the spell is cast
/// for.
structure OptionalCost {
    /// The index to send back in the cast action's optionalCosts.
    @required
    index: Integer

    /// The name of the cost, such as "Kicker" or "Offspring".
    @required
    label: String

    /// The mana the cost adds, in CR 107.4 notation. Empty when the cost
    /// has no mana.
    @required
    manaCost: StringList

    /// CR 601.2f: the total cost, with X as zero, of casting the card for
    /// its mana cost with this cost paid and no other optional cost, after
    /// the cost increases and reductions that apply now.
    @required
    totalManaCost: StringList
}

list AbilityCostList {
    member: AbilityCostInfo
}

/// CR 118: one cost of an activated ability.
structure AbilityCostInfo {
    @required
    kind: AbilityCostKind

    /// How many: the life, energy, counters, cards or permanents. For
    /// LOYALTY it is the change in loyalty counters and can be negative.
    amount: Integer

    /// The cost as rules text, such as "Pay 1 life".
    @required
    description: String
}

enum AbilityCostKind {
    TAP
    SACRIFICE_SELF
    SACRIFICE
    PAY_LIFE
    EXILE_SELF
    DISCARD
    PAY_ENERGY
    REMOVE_COUNTERS
    LOYALTY
    EXERT
}

list AttackTargetList {
    member: AttackTargetInfo
}

/// CR 508.1b: something a creature can attack.
structure AttackTargetInfo {
    /// The defending player.
    @required
    playerId: String

    /// Present when the creature would attack this planeswalker, which
    /// playerId controls, instead of the player.
    planeswalkerId: Long
}

list TargetRequirementList {
    member: TargetRequirement
}

/// One target of a spell or ability.
structure TargetRequirement {
    @required
    validKinds: TargetKindList

    /// CR 115.1: every player and object that can be this target now. One
    /// kind stands for several rules ("target creature" and "target creature
    /// you control" are both CREATURE), and hexproof and protection remove
    /// choices, so a client chooses this target from this list. When
    /// relation is present, the list has every target that some choice of
    /// the earlier target allows.
    @required
    legalTargets: TargetList

    /// CR 115.1, 601.2c: present when an earlier target restricts this one,
    /// such as "target creature that player controls". A client offers the
    /// targets that relation lists for the earlier target the player chose.
    /// The server refuses any other pair.
    relation: TargetRelation
}

/// CR 115.1: what a target can be for each choice of an earlier target.
structure TargetRelation {
    /// The index in targetRequirements of the earlier target.
    @required
    ofTarget: Integer

    /// One entry for each legal choice of the earlier target.
    @required
    choices: RelatedTargetsList
}

list RelatedTargetsList {
    member: RelatedTargets
}

structure RelatedTargets {
    /// A legal choice of the earlier target.
    @required
    earlierTarget: SpellTarget

    /// Every player and object that can be the later target when the
    /// earlier target is earlierTarget.
    @required
    legalTargets: TargetList
}

list TargetKindList {
    member: TargetKind
}

enum TargetKind {
    PLAYER

    CREATURE

    PLANESWALKER

    /// CR 310: "any target" includes a battle (CR 115.4).
    BATTLE

    ARTIFACT

    ENCHANTMENT

    LAND

    PERMANENT

    SPELL
}

enum LegalActionType {
    PASS_PRIORITY
    PLAY_LAND
    CAST_SPELL
    ACTIVATE_MANA_ABILITY
    ACTIVATE_ABILITY
    DECLARE_ATTACKERS
    DECLARE_BLOCKERS
    CHOOSE_FIRST_PLAYER
    KEEP_HAND
    MULLIGAN
    CONCEDE
    MAKE_CHOICE
    REVEAL_OPENING_HAND
}

// --- Card Image ---
/// Get the image URL for a card by oracle ID.
@readonly
@http(method: "GET", uri: "/cards/{oracleId}/image")
operation GetCardImage {
    input: GetCardImageInput
    output: GetCardImageOutput
    errors: [
        NotFoundError
        ServerError
    ]
}

@input
structure GetCardImageInput {
    @required
    @httpLabel
    oracleId: String

    @httpQuery("version")
    version: String
}

@output
structure GetCardImageOutput {
    @required
    imageUrl: String
}

// --- Combat Info ---
structure CombatInfo {
    @required
    attackers: CombatAttackerList

    @required
    blockers: CombatBlockerList
}

list CombatAttackerList {
    member: CombatAttackerInfo
}

structure CombatAttackerInfo {
    @required
    objectId: Long

    /// CR 506.2: The defending player.
    @required
    targetPlayerId: String

    /// Present when the creature attacks this planeswalker.
    targetPlaneswalkerId: Long
}

list CombatBlockerList {
    member: CombatBlockerInfo
}

structure CombatBlockerInfo {
    @required
    objectId: Long

    @required
    blockingId: Long
}

// --- Stack Info ---
list StackEntryList {
    member: StackEntryInfo
}

structure StackEntryInfo {
    @required
    name: String

    @required
    controller: String

    objectId: Long

    oracleId: String

    /// Human-readable ability text (for triggered/activated abilities on the stack).
    abilityText: String

    @required
    targets: TargetList

    /// CR 604.3: the power of a spell with a power, after the abilities
    /// that define it in every zone.
    effectivePower: Integer

    /// CR 604.3: the toughness of a spell with a toughness, after the
    /// abilities that define it in every zone.
    effectiveToughness: Integer
}

// --- Player Zone Map ---
list PlayerZoneMap {
    member: PlayerZoneEntry
}

structure PlayerZoneEntry {
    @required
    playerId: String

    @required
    cards: CardInfoList
}
