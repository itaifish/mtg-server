$version: "2.0"

namespace com.mtg.server

use smithy.framework#ValidationException

// --- Lobby Operations ---
@http(method: "POST", uri: "/games")
operation CreateGame {
    input: CreateGameInput
    output: CreateGameOutput
    errors: [
        ValidationException
        ServerError
    ]
}

@input
structure CreateGameInput {
    @required
    format: GameFormat

    @required
    gameName: GameName

    @required
    playerName: PlayerName

    @required
    decklist: Decklist

    /// Cards outside the game that wish effects can reach. At most 15.
    sideboard: Sideboard

    /// Without it the game has no time limit.
    timeBank: TimeBank

    /// Makes the game the first game of a match. Without it the game stands
    /// alone.
    matchLength: MatchLength

    /// Seats the trained bot as the opponent and starts the game. No other
    /// player can join. Refused while GetBotOpponent reports the bot as not
    /// available.
    botOpponent: BotOpponent
}

/// The deck the trained bot plays. A game with a bot allows each deck at most
/// 128 distinct cards, main deck and sideboard counted apart.
structure BotOpponent {
    @required
    decklist: Decklist

    /// Cards outside the game that wish effects can reach. At most 15.
    sideboard: Sideboard
}

@output
structure CreateGameOutput {
    @required
    gameId: String

    @required
    playerId: String

    /// Send this as the x-mtg-player-token header on every later request for
    /// this player.
    @required
    playerToken: PlayerToken

    /// Set when the game is the first game of a match.
    matchId: String
}

@http(method: "POST", uri: "/games/{gameId}/join")
operation JoinGame {
    input: JoinGameInput
    output: JoinGameOutput
    errors: [
        ValidationException
        NotFoundError
        GameFullError
        ServerError
    ]
}

@input
structure JoinGameInput {
    @required
    @httpLabel
    gameId: String

    @required
    playerName: PlayerName

    @required
    decklist: Decklist

    /// Cards outside the game that wish effects can reach. At most 15.
    sideboard: Sideboard
}

@output
structure JoinGameOutput {
    @required
    playerId: String

    /// Send this as the x-mtg-player-token header on every later request for
    /// this player.
    @required
    playerToken: PlayerToken

    /// Set when the game is the first game of a match.
    matchId: String
}

/// Whether this server can seat the trained bot as an opponent.
@readonly
@http(method: "GET", uri: "/bot-opponent")
operation GetBotOpponent {
    input: GetBotOpponentInput
    output: GetBotOpponentOutput
    errors: [
        ServerError
    ]
}

@input
structure GetBotOpponentInput {}

@output
structure GetBotOpponentOutput {
    @required
    available: Boolean

    /// Why the bot is not available. Absent when it is.
    unavailableReason: String

    /// The ids of the preset decks the bot was trained to play and to play
    /// against. It accepts any other deck too.
    @required
    trainedDeckIds: StringList
}

/// Leave a game lobby. Only allowed during WAITING_FOR_PLAYERS.
/// If the last player leaves, the game is deleted.
@http(method: "POST", uri: "/games/{gameId}/leave")
operation LeaveGame {
    input: LeaveGameInput
    output: LeaveGameOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure LeaveGameInput {
    @required
    @httpLabel
    gameId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken
}

@output
structure LeaveGameOutput {
    @required
    gameId: String

    @required
    playersRemaining: Integer
}

/// List available game lobbies.
@readonly
@http(method: "GET", uri: "/games")
operation ListGames {
    input: ListGamesInput
    output: ListGamesOutput
    errors: [
        ValidationException
        ServerError
    ]
}

@input
structure ListGamesInput {
    @httpQuery("status")
    status: GameStatus

    @httpQuery("search")
    @length(max: 64)
    search: String

    @httpQuery("limit")
    limit: Integer

    @httpQuery("offset")
    offset: Integer
}

@output
structure ListGamesOutput {
    @required
    games: GameSummaryList
}

list GameSummaryList {
    member: GameSummary
}

structure GameSummary {
    @required
    gameId: String

    @required
    name: String

    @required
    status: GameStatus

    @required
    playerCount: Integer

    @required
    format: GameFormat
}

/// Mark a player as ready. When all players are ready, the game starts
/// and transitions to the mulligan phase.
@http(method: "POST", uri: "/games/{gameId}/ready")
operation SetReady {
    input: SetReadyInput
    output: SetReadyOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure SetReadyInput {
    @required
    @httpLabel
    gameId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    @required
    ready: Boolean
}

@output
structure SetReadyOutput {
    @required
    gameId: String

    @required
    allReady: Boolean

    @required
    status: GameStatus
}
