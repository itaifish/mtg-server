use mtg_engine::game::match_state::{
    DeckCard, GameResult, MatchDeck, MatchLength, MatchState, MatchStatus, PlayOrDraw,
};
use mtg_engine::game::state::Timestamp;
use mtg_server_sdk::model::{self as api, DeckCardCount, DeckCardName, Decklist, Sideboard};
use mtg_server_sdk::types::DateTime;

use crate::conversions::{deck_entries, entry_parts, sideboard_entries, Convert, ConvertInto};

impl Convert<MatchLength> for api::MatchLength {
    fn convert(length: MatchLength) -> Self {
        match length {
            MatchLength::BestOfOne => Self::BestOfOne,
            MatchLength::BestOfThree => Self::BestOfThree,
        }
    }
}

impl Convert<&api::MatchLength> for MatchLength {
    fn convert(length: &api::MatchLength) -> Self {
        match length {
            api::MatchLength::BestOfOne => Self::BestOfOne,
            api::MatchLength::BestOfThree => Self::BestOfThree,
        }
    }
}

impl Convert<MatchStatus> for api::MatchStatus {
    fn convert(status: MatchStatus) -> Self {
        match status {
            MatchStatus::InGame => Self::InGame,
            MatchStatus::Sideboarding => Self::Sideboarding,
            MatchStatus::Finished => Self::Finished,
        }
    }
}

impl Convert<PlayOrDraw> for api::PlayOrDraw {
    fn convert(choice: PlayOrDraw) -> Self {
        match choice {
            PlayOrDraw::Play => Self::Play,
            PlayOrDraw::Draw => Self::Draw,
        }
    }
}

impl Convert<&api::PlayOrDraw> for PlayOrDraw {
    fn convert(choice: &api::PlayOrDraw) -> Self {
        match choice {
            api::PlayOrDraw::Play => Self::Play,
            api::PlayOrDraw::Draw => Self::Draw,
        }
    }
}

/// The deck in a request. The error is a message for the client.
pub(crate) fn requested_deck(
    decklist: &[api::DecklistEntry],
    sideboard: &[api::DecklistEntry],
) -> Result<MatchDeck, String> {
    let main = deck_entries(decklist.iter().map(entry_parts))?;
    let sideboard = sideboard_entries(sideboard.iter().map(entry_parts))?;
    Ok(MatchDeck::from_entries(&main, &sideboard))
}

fn api_entries(cards: &[DeckCard]) -> Result<Vec<api::DecklistEntry>, String> {
    cards
        .iter()
        .map(|card| {
            let count = i32::try_from(card.count).map_err(|e| e.to_string())?;
            Ok(api::DecklistEntry {
                card_name: DeckCardName::try_from(card.card_name.clone())
                    .map_err(|e| e.to_string())?,
                count: DeckCardCount::try_from(count).map_err(|e| e.to_string())?,
            })
        })
        .collect()
}

fn api_deck(deck: &MatchDeck) -> Result<api::MatchDeck, String> {
    Ok(api::MatchDeck {
        decklist: Decklist::try_from(api_entries(&deck.main)?).map_err(|e| e.to_string())?,
        sideboard: Sideboard::try_from(api_entries(&deck.sideboard)?).map_err(|e| e.to_string())?,
    })
}

fn api_time(time: Timestamp) -> DateTime {
    DateTime::from_millis(i64::try_from(time.as_millis()).unwrap_or(i64::MAX))
}

fn game_number(index: usize) -> i32 {
    i32::try_from(index + 1).unwrap_or(i32::MAX)
}

/// What a client sees of the match. Only `viewer`, the player whose token
/// came with the request, sees a deck.
pub(crate) fn match_view(
    state: &MatchState,
    viewer: Option<&str>,
) -> Result<api::MatchView, String> {
    let your_deck = viewer
        .and_then(|player_id| state.seat(player_id))
        .map(|seat| api_deck(&seat.deck))
        .transpose()?;
    Ok(api::MatchView {
        match_id: state.match_id.clone(),
        length: state.length.convert_into(),
        status: state.status().convert_into(),
        players: state
            .seats
            .iter()
            .map(|seat| api::MatchPlayer {
                player_id: seat.player_id.clone(),
                name: seat.name.clone(),
                wins: i32::try_from(state.wins(&seat.player_id)).unwrap_or(i32::MAX),
                deck_submitted: seat.deck_submitted,
            })
            .collect(),
        games: state
            .games
            .iter()
            .enumerate()
            .map(|(index, game)| api::MatchGame {
                game_number: game_number(index),
                game_id: game.game_id.clone(),
                finished: game.result.is_some(),
                winner_id: match &game.result {
                    Some(GameResult::Won(winner)) => Some(winner.clone()),
                    Some(GameResult::Drawn) | None => None,
                },
            })
            .collect(),
        current_game_id: state.current_game().game_id.clone(),
        play_order_chooser: (state.status() == MatchStatus::Sideboarding)
            .then(|| state.next_chooser().cloned())
            .flatten(),
        play_or_draw: state.play_or_draw.map(ConvertInto::convert_into),
        winner_id: state.winner().cloned(),
        conceded_by: state.conceded_by().cloned(),
        your_deck,
        sideboarding_deadline: state.running_sideboarding_deadline().map(api_time),
    })
}
