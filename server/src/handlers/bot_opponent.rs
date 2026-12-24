use std::sync::Arc;

use mtg_engine::deck::bot_list::validate_bot_deck;
use mtg_engine::deck::format::Format;
use mtg_engine::engine::actions::pregame;
use mtg_engine::game::match_state::MatchSeat;
use mtg_engine::game::state::{GameState, Player};
use mtg_server_sdk::error::GetBotOpponentError;
use mtg_server_sdk::model::{BotOpponent as BotOpponentInput, DecklistEntry};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};
use uuid::Uuid;

use crate::bot::{BotDrivers, BotOpponent, BOT_PLAYER_NAME};
use crate::conversions::{deck_entries, entry_parts, sideboard_entries};
use crate::handler_helpers::InvalidInput;

use super::lobby::load_decklist;
use super::matches::view::requested_deck;

/// The person sees this when the server plays as many bot games as it can.
pub(crate) const NO_ROOM_FOR_A_BOT_GAME_MESSAGE: &str =
    "The server is playing as many bot games as it can. Try again in a few minutes.";

/// A decklist and a sideboard as a client sends them.
pub(super) type ClientDeck<'a> = (&'a [DecklistEntry], &'a [DecklistEntry]);

pub async fn get_bot_opponent(
    _input: input::GetBotOpponentInput,
    Extension(bots): Extension<Arc<BotDrivers>>,
) -> Result<output::GetBotOpponentOutput, GetBotOpponentError> {
    let unavailable = bots.opponent().unavailable();
    Ok(output::GetBotOpponentOutput {
        available: unavailable.is_none(),
        unavailable_reason: unavailable.map(|why| why.reason().to_string()),
        trained_deck_ids: BotOpponent::trained_deck_ids(),
    })
}

/// A game with a bot limits how many distinct cards a deck has, because the
/// bot reads each list as one token per distinct card.
fn check_bot_list(format: Format, (decklist, sideboard): ClientDeck) -> Result<(), InvalidInput> {
    let main = deck_entries(decklist.iter().map(entry_parts)).map_err(InvalidInput)?;
    let sideboard = sideboard_entries(sideboard.iter().map(entry_parts)).map_err(InvalidInput)?;
    validate_bot_deck(format, &main, &sideboard).map_err(|error| InvalidInput(error.to_string()))
}

/// Refuses a new bot game while the server plays as many as it can.
pub(super) fn check_room(bots: &BotDrivers) -> Result<(), InvalidInput> {
    if bots.has_room_for_a_game() {
        Ok(())
    } else {
        Err(InvalidInput(NO_ROOM_FOR_A_BOT_GAME_MESSAGE.to_string()))
    }
}

/// Seats the bot in the new game `state`, whose one player `human_id` has
/// loaded the deck `human_deck`. Refused while the server offers no bot.
/// The bot gets no player token, so no request can act as it. Both seats
/// are then ready, which starts the game with the choice of who plays
/// first, and leaves no free seat to join. Returns the bot's seat for a
/// match.
pub(super) fn seat_bot(
    offered: &BotOpponent,
    state: &mut GameState,
    format: Format,
    human_id: &str,
    human_deck: ClientDeck,
    bot: &BotOpponentInput,
) -> Result<MatchSeat, InvalidInput> {
    if let Some(why) = offered.unavailable() {
        return Err(InvalidInput(why.reason().to_string()));
    }
    let bot_sideboard = bot
        .sideboard
        .as_ref()
        .map(|sideboard| sideboard.inner().as_slice());
    let bot_deck: ClientDeck = (bot.decklist.inner(), bot_sideboard.unwrap_or_default());
    check_bot_list(format, human_deck)?;
    check_bot_list(format, bot_deck)?;

    let bot_id = Uuid::new_v4().to_string();
    state.add_player(Player::bot(bot_id.clone(), BOT_PLAYER_NAME));
    load_decklist(state, &bot_id, format, bot_deck.0, bot_sideboard)?;
    for player_id in [human_id, bot_id.as_str()] {
        pregame::set_ready(state, player_id, true)
            .map_err(|error| InvalidInput(error.to_string()))?;
    }
    let deck = requested_deck(bot_deck.0, bot_deck.1).map_err(InvalidInput)?;
    Ok(MatchSeat::bot(bot_id, BOT_PLAYER_NAME, deck))
}
