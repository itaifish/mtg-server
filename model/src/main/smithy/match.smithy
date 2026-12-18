$version: "2.0"

namespace com.mtg.server

use smithy.framework#ValidationException

/// How many games a match can take. A best-of-three match ends when a
/// player wins two games.
enum MatchLength {
    BEST_OF_ONE
    BEST_OF_THREE
}

enum MatchStatus {
    /// A game of the match is being played.
    IN_GAME

    /// The last game ended. Both players submit a deck for the next game,
    /// and the chooser picks play or draw.
    SIDEBOARDING

    FINISHED
}

/// CR 103.1: the chooser takes the first turn or lets the opponent take it.
enum PlayOrDraw {
    PLAY
    DRAW
}

structure MatchGame {
    @required
    gameNumber: Integer

    @required
    gameId: String

    @required
    finished: Boolean

    /// Missing while the game runs, and when it ended in a draw.
    winnerId: String
}

list MatchGameList {
    member: MatchGame
}

structure MatchPlayer {
    @required
    playerId: String

    @required
    name: String

    @required
    wins: Integer

    /// Whether the player has submitted a deck for the next game.
    @required
    deckSubmitted: Boolean
}

list MatchPlayerList {
    member: MatchPlayer
}

/// The main deck and sideboard a player brings to the next game.
structure MatchDeck {
    @required
    decklist: Decklist

    @required
    sideboard: Sideboard
}

structure MatchView {
    @required
    matchId: String

    @required
    length: MatchLength

    @required
    status: MatchStatus

    @required
    players: MatchPlayerList

    @required
    games: MatchGameList

    /// The game being played, or the last game when no game is running.
    @required
    currentGameId: String

    /// The player who picks play or draw for the next game.
    playOrderChooser: String

    /// The choice for the next game, once the chooser made it.
    playOrDraw: PlayOrDraw

    /// Missing until the match ends, and when it ended in a draw.
    winnerId: String

    /// CR 104.3a: the player who conceded the match. A player who still owes
    /// a deck or the play or draw choice when sideboarding time runs out
    /// concedes too. Missing when the match ended on games won or in a draw.
    concededBy: String

    /// The deck of the player whose token came with the request.
    yourDeck: MatchDeck

    /// When the time to sideboard for the next game runs out. Present while
    /// the status is SIDEBOARDING. After this time a player who still owes a
    /// deck or the play or draw choice concedes the match, and the match is
    /// a draw when both players owe one.
    @timestampFormat("date-time")
    sideboardingDeadline: Timestamp
}

/// The match a game belongs to. Anyone can read the score; only a player's
/// token returns that player's deck.
@readonly
@http(method: "GET", uri: "/games/{gameId}/match")
operation GetMatch {
    input: GetMatchInput
    output: GetMatchOutput
    errors: [
        ValidationException
        NotFoundError
        ServerError
    ]
}

@input
structure GetMatchInput {
    @required
    @httpLabel
    gameId: String

    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken
}

@output
structure GetMatchOutput {
    @required
    match: MatchView
}

/// Sets the deck for the next game. The main deck and sideboard together
/// must hold the cards the player registered, and the deck must stay legal.
@http(method: "POST", uri: "/matches/{matchId}/deck")
operation SubmitMatchDeck {
    input: SubmitMatchDeckInput
    output: SubmitMatchDeckOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure SubmitMatchDeckInput {
    @required
    @httpLabel
    matchId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    @required
    decklist: Decklist

    @required
    sideboard: Sideboard
}

@output
structure SubmitMatchDeckOutput {
    @required
    match: MatchView
}

/// The loser of the last game picks play or draw for the next one.
@http(method: "POST", uri: "/matches/{matchId}/play-order")
operation ChoosePlayOrDraw {
    input: ChoosePlayOrDrawInput
    output: ChoosePlayOrDrawOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure ChoosePlayOrDrawInput {
    @required
    @httpLabel
    matchId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    @required
    choice: PlayOrDraw
}

@output
structure ChoosePlayOrDrawOutput {
    @required
    match: MatchView
}

/// Concedes the game being played, if any, and the match.
@http(method: "POST", uri: "/matches/{matchId}/concede")
operation ConcedeMatch {
    input: ConcedeMatchInput
    output: ConcedeMatchOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure ConcedeMatchInput {
    @required
    @httpLabel
    matchId: String

    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken
}

@output
structure ConcedeMatchOutput {
    @required
    match: MatchView
}

/// Pairs the players of a finished game for a rematch, so that both end up
/// in one lobby. The server keeps one rematch lobby for each finished game,
/// or for the whole match when the game is part of one.
///
/// - With `rematchGameId` and the `x-mtg-lobby-token` of this player's seat
///   in that lobby, the server records the lobby unless it already holds
///   another lobby that still has a free seat.
/// - Without it, the server changes nothing.
///
/// Both answer with the lobby the server holds. A player who opened another
/// lobby leaves it and joins the one in the answer.
@http(method: "POST", uri: "/games/{gameId}/rematch")
operation OfferRematch {
    input: OfferRematchInput
    output: OfferRematchOutput
    errors: [
        ValidationException
        NotFoundError
        UnauthorizedError
        IllegalActionError
        ServerError
    ]
}

@input
structure OfferRematchInput {
    /// The finished game.
    @required
    @httpLabel
    gameId: String

    /// A player of the finished game.
    @required
    playerId: String

    @required
    @httpHeader("x-mtg-player-token")
    playerToken: PlayerToken

    /// The lobby this player opened for the rematch.
    rematchGameId: String

    /// The token of this player's seat in `rematchGameId`. An offer without
    /// it is refused, so a player can offer only a lobby they sit in.
    @httpHeader("x-mtg-lobby-token")
    lobbyToken: PlayerToken
}

@output
structure OfferRematchOutput {
    /// The lobby both players join. Missing when no player has offered a
    /// lobby that still has a free seat.
    rematchGameId: String
}
