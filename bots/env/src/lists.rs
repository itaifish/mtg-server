//! Each seat's list as the copies the lobby made from it, and the deck
//! tokens a seat sees for its list.

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::lists::{ListCopies, OwnList};
use mtg_bots_contract::vocab::{Seat, Section};
use mtg_engine::game::card::{CardInstance, ObjectId};
use mtg_engine::game::state::{is_face_down, GameState};

use crate::view::{Visible, Where};

/// One seat's copies, keyed by each card's copy key: the object id the lobby
/// gave it, which stays the key when the engine renews the card's id
/// (CR 400.7).
pub(crate) type SeatCopies = ListCopies<ObjectId>;

/// The copies the lobby loaded for `player_id`, read before the first
/// mulligan: every library card is a main deck copy and every sideboard card
/// a sideboard copy. Each copy keeps the card it was printed as, so an
/// object that later becomes a copy of another card still counts as itself.
pub(crate) fn starting_copies(
    state: &GameState,
    player_id: &str,
    tables: &Tables,
) -> Result<SeatCopies, String> {
    let zones = state
        .player_zones
        .get(player_id)
        .ok_or_else(|| format!("the lobby has no zones for {player_id}"))?;
    let printed = |id: &ObjectId| {
        state
            .objects
            .get(id)
            .and_then(|card| tables.cards.id(&card.definition.name))
            .unwrap_or(CardId::UNKNOWN)
    };
    let main = zones
        .library
        .iter()
        .map(|id| (*id, Section::Main, printed(id)));
    let sideboard = zones
        .sideboard
        .iter()
        .map(|id| (*id, Section::Sideboard, printed(id)));
    ListCopies::new(main.chain(sideboard)).map_err(|error| error.to_string())
}

/// The copies of `player_id` in a game that is past its mulligans and has
/// taken no action yet. Every card the player owns outside the sideboard is
/// a main deck copy, wherever the mulligans left it.
pub(crate) fn kept_copies(
    state: &GameState,
    player_id: &str,
    tables: &Tables,
) -> Result<SeatCopies, String> {
    let zones = state
        .player_zones
        .get(player_id)
        .ok_or_else(|| format!("the game has no zones for {player_id}"))?;
    let copies = state
        .objects
        .values()
        .filter(|card| card.owner == player_id)
        .map(|card| {
            let section = if zones.sideboard.contains(&card.id) {
                Section::Sideboard
            } else {
                Section::Main
            };
            let printed = tables
                .cards
                .id(&card.definition.name)
                .unwrap_or(CardId::UNKNOWN);
            (card.copy_key(), section, printed)
        });
    ListCopies::new(copies).map_err(|error| error.to_string())
}

/// The seat's deck tokens. A main deck copy is seen while the seat sees it
/// outside the library, unless the opponent controls it face down. A
/// sideboard copy is accounted for once it leaves the sideboard, wherever it
/// goes next.
pub(crate) fn own_list(
    state: &GameState,
    seat: Seat,
    player_id: &str,
    copies: &SeatCopies,
    visible: &[Visible],
) -> OwnList {
    let sideboard = state
        .player_zones
        .get(player_id)
        .map(|zones| &zones.sideboard);
    let hidden_face = |seen: &Visible| {
        seen.controller != seat
            && state
                .objects
                .get(&seen.card_object)
                .is_some_and(is_face_down)
    };
    let copy_key = |id: &ObjectId| state.objects.get(id).map(CardInstance::copy_key);
    copies.tally(|object, section| match section {
        Section::Main => visible.iter().any(|seen| {
            seen.id == seen.card_object
                && copy_key(&seen.card_object) == Some(*object)
                && seen.place != Where::Library
                && !hidden_face(seen)
        }),
        Section::Sideboard => {
            !sideboard.is_some_and(|cards| cards.iter().any(|card| copy_key(card) == Some(*object)))
        }
    })
}
