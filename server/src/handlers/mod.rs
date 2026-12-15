use mtg_server_sdk::{input, output};

mod cards;
mod gameplay;
mod lobby;

pub use cards::get_card_image;
pub use gameplay::{get_game_state, get_legal_actions, submit_action};
pub use lobby::{create_game, join_game, leave_game, list_games, set_ready};

const PING_STATUS_OK: &str = "ok";

pub async fn ping(_input: input::PingInput) -> output::PingOutput {
    output::PingOutput {
        status: PING_STATUS_OK.to_string(),
    }
}

#[cfg(test)]
mod tests_cards;
#[cfg(test)]
mod tests_cast_choices;
#[cfg(test)]
mod tests_cast_x;
#[cfg(test)]
mod tests_expected_action_count;
#[cfg(test)]
mod tests_gameplay;
#[cfg(test)]
mod tests_list_games_search;
#[cfg(test)]
mod tests_lobby;
#[cfg(test)]
mod tests_lobby_seating;
#[cfg(test)]
mod tests_lobby_validation;
