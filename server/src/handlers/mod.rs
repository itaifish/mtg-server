use std::sync::Arc;
use std::time::Duration;

use mtg_server_sdk::error::{PingError, ServerError};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::store::GameStore;

mod bot_opponent;
mod cards;
mod gameplay;
mod lobby;
mod matches;

pub use bot_opponent::get_bot_opponent;
#[cfg(test)]
pub(crate) use bot_opponent::NO_ROOM_FOR_A_BOT_GAME_MESSAGE;
pub use cards::{get_card, get_card_image, list_implemented_cards};
pub(crate) use gameplay::lose_on_time;
pub use gameplay::{get_game_state, get_legal_actions, submit_action};
pub use lobby::{create_game, join_game, leave_game, list_games, set_ready};
pub use matches::{
    choose_play_or_draw, concede_match, get_match, offer_rematch, submit_match_deck,
};

const PING_STATUS_OK: &str = "ok";
const DB_UNAVAILABLE_MESSAGE: &str = "database unavailable";
const DB_HEALTH_TIMEOUT: Duration = Duration::from_secs(1);

pub async fn ping(
    _input: input::PingInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::PingOutput, PingError> {
    let healthy = matches!(
        tokio::time::timeout(DB_HEALTH_TIMEOUT, store.health_check()).await,
        Ok(Ok(()))
    );
    if !healthy {
        tracing::error!("database health check failed");
        return Err(PingError::ServerError(ServerError {
            message: DB_UNAVAILABLE_MESSAGE.into(),
        }));
    }

    Ok(output::PingOutput {
        status: PING_STATUS_OK.to_string(),
    })
}

#[cfg(test)]
mod tests_bot_opponent;
#[cfg(test)]
mod tests_cards;
#[cfg(test)]
mod tests_cards_api;
#[cfg(test)]
mod tests_cast_choices;
#[cfg(test)]
mod tests_cast_way;
#[cfg(test)]
mod tests_cast_x;
#[cfg(test)]
mod tests_decision_version;
#[cfg(test)]
mod tests_expected_action_count;
#[cfg(test)]
mod tests_face_down_view;
#[cfg(test)]
mod tests_gameplay;
#[cfg(test)]
mod tests_list_games_search;
#[cfg(test)]
mod tests_lobby;
#[cfg(test)]
mod tests_lobby_format;
#[cfg(test)]
mod tests_lobby_seating;
#[cfg(test)]
mod tests_lobby_validation;
#[cfg(test)]
mod tests_out_of_time_multiplayer;
#[cfg(test)]
mod tests_realtime;
