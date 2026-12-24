$version: "2.0"

namespace com.mtg.server

use aws.protocols#restJson1

@title("Magic: The Gathering Game Server")
@restJson1
service MtgService {
    version: "2026-03-22"
    operations: [
        // Health
        Ping
        // Lobby
        CreateGame
        JoinGame
        LeaveGame
        ListGames
        SetReady
        GetBotOpponent
        // Gameplay
        GetGameState
        GetCardImage
        GetCard
        ListImplementedCards
        SubmitAction
        GetLegalActions
        // Match
        GetMatch
        SubmitMatchDeck
        ChoosePlayOrDraw
        ConcedeMatch
        OfferRematch
    ]
    errors: [
        WriteUnconfirmedError
    ]
}

// --- Health ---
@readonly
@http(method: "GET", uri: "/ping")
operation Ping {
    input: PingInput
    output: PingOutput
    errors: [
        ServerError
    ]
}

@input
structure PingInput {}

@output
structure PingOutput {
    @required
    status: String
}

// --- Enums ---
enum GameFormat {
    STANDARD
    MODERN
    LEGACY
    VINTAGE
    COMMANDER
    PIONEER
    PAUPER
    DRAFT
}

enum GameStatus {
    WAITING_FOR_PLAYERS
    CHOOSING_PLAY_ORDER
    MULLIGAN
    IN_PROGRESS
    FINISHED
}

enum GamePhase {
    UNTAP
    UPKEEP
    DRAW
    PRECOMBAT_MAIN
    BEGINNING_OF_COMBAT
    DECLARE_ATTACKERS
    DECLARE_BLOCKERS
    FIRST_STRIKE_DAMAGE
    COMBAT_DAMAGE
    END_OF_COMBAT
    POSTCOMBAT_MAIN
    END_STEP
    CLEANUP
}

// --- Shared Structures ---
structure DecklistEntry {
    @required
    cardName: DeckCardName

    @required
    count: DeckCardCount
}

@length(min: 1, max: 150)
string DeckCardName

/// A deck holds at most 1000 cards, so no entry asks for more.
@range(min: 1, max: 1000)
integer DeckCardCount

@length(max: 250)
list Decklist {
    member: DecklistEntry
}

/// CR 100.4a: a Constructed sideboard has at most 15 cards.
@length(max: 15)
list Sideboard {
    member: DecklistEntry
}

@length(min: 1, max: 64)
string GameName

@length(min: 1, max: 32)
string PlayerName

structure PlayerInfo {
    @required
    playerId: String

    @required
    name: String

    @required
    lifeTotal: Integer

    @required
    ready: Boolean

    @required
    handSize: Integer

    @required
    librarySize: Integer

    @required
    poisonCounters: Integer

    /// How many times this player has mulliganed (during mulligan phase).
    @required
    mulliganCount: Integer

    /// Whether this player has kept their hand (during mulligan phase).
    @required
    hasKept: Boolean

    /// CR 107.14: Energy counters.
    @required
    energy: Integer

    /// Current mana in the player's mana pool.
    @required
    manaPool: ManaPoolInfo

    /// CR 104.3: the player lost the game or conceded.
    @required
    hasLost: Boolean

    /// CR 104.3a: true when the player conceded. A player whose time ran
    /// out is treated as conceding and is also named in the clock's
    /// timedOutPlayerId. Absent when the player did not concede.
    conceded: Boolean
}

structure ManaPoolInfo {
    @required
    white: ManaPoolSlotInfo

    @required
    blue: ManaPoolSlotInfo

    @required
    black: ManaPoolSlotInfo

    @required
    red: ManaPoolSlotInfo

    @required
    green: ManaPoolSlotInfo

    @required
    colorless: ManaPoolSlotInfo
}

structure ManaPoolSlotInfo {
    @required
    unrestricted: Integer

    @required
    restricted: RestrictedManaList
}

list RestrictedManaList {
    member: RestrictedManaInfo
}

structure RestrictedManaInfo {
    @required
    amount: Integer

    @required
    restriction: String
}

list PlayerList {
    member: PlayerInfo
}

/// Secret issued to one player by CreateGame or JoinGame. The server derives
/// the acting player from this token.
@sensitive
string PlayerToken

// --- Errors ---
@error("server")
@httpError(500)
structure ServerError {
    @required
    message: String
}

/// A write lost its reply, and another server changed the same game or match
/// before this server could check whether the write landed. Read the game or
/// match again before sending the request again. The error is not marked
/// retryable, because a client that sends the same request again could apply
/// the change twice.
@error("server")
@httpError(503)
structure WriteUnconfirmedError {
    @required
    message: String
}

@error("client")
@httpError(404)
structure NotFoundError {
    @required
    message: String
}

/// The player token is missing, or does not belong to the named player.
@error("client")
@httpError(401)
structure UnauthorizedError {
    @required
    message: String
}

@error("client")
@httpError(409)
structure GameFullError {
    @required
    message: String
}

@error("client")
@httpError(400)
structure IllegalActionError {
    @required
    message: String
}
