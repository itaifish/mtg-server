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

    /// The deck of the player whose token came with the request.
    yourDeck: MatchDeck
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
