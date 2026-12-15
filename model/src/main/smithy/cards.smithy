$version: "2.0"

namespace com.mtg.server

// --- Card Data Operations ---
/// Card text and characteristics for one implemented card, by exact name.
/// The operation is public: card data is printed on the card and hides nothing.
@readonly
@http(method: "GET", uri: "/cards/lookup")
operation GetCard {
    input: GetCardInput
    output: GetCardOutput
    errors: [
        NotFoundError
        ServerError
    ]
}

@input
structure GetCardInput {
    @required
    @httpQuery("name")
    @length(min: 1, max: 150)
    name: String
}

@output
structure GetCardOutput {
    @required
    card: CardData
}

/// One card's printed characteristics. `faces` holds both faces of a
/// double-faced or split card, front face first. Single-faced cards have one
/// entry.
structure CardData {
    @required
    name: String

    @required
    oracleId: String

    @required
    typeLine: String

    @required
    oracleText: String

    /// CR 107.4 notation, for example "{1}{R}". Empty when the card has no
    /// mana cost, as a land does.
    @required
    manaCost: String

    @required
    colors: CardColorList

    power: String

    toughness: String

    loyalty: String

    /// The image URL of the existing GetCardImage operation's Scryfall path.
    @required
    imageUrl: String

    @required
    faces: CardFaceList
}

structure CardFace {
    @required
    name: String

    @required
    typeLine: String

    @required
    oracleText: String

    @required
    manaCost: String

    @required
    colors: CardColorList

    power: String

    toughness: String

    loyalty: String
}

/// CR 105.1: the five colors, in white, blue, black, red, green order.
list CardColorList {
    member: CardColor
}

enum CardColor {
    WHITE
    BLUE
    BLACK
    RED
    GREEN
}

list CardFaceList {
    member: CardFace
}

/// The cards the server can build a deck from, sorted by name.
@readonly
@http(method: "GET", uri: "/cards")
operation ListImplementedCards {
    input: ListImplementedCardsInput
    output: ListImplementedCardsOutput
    errors: [
        ServerError
    ]
}

@input
structure ListImplementedCardsInput {
    @httpQuery("limit")
    @range(min: 1, max: 250)
    limit: Integer

    @httpQuery("offset")
    @range(min: 0, max: 10000)
    offset: Integer
}

@output
structure ListImplementedCardsOutput {
    @required
    cards: ImplementedCardList

    @required
    totalCount: Integer

    /// The offset of the next page. Absent when this page reaches the end.
    nextOffset: Integer
}

list ImplementedCardList {
    member: ImplementedCard
}

structure ImplementedCard {
    @required
    name: String

    /// One line: mana cost, type line and power/toughness or loyalty.
    @required
    summary: String
}
