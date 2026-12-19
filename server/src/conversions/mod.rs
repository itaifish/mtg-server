//! Conversions between the engine types and the generated API types. The API
//! types are named through the `api` alias, because many of them share a name
//! with an engine type.

mod actions;
mod cards;
mod convert;
mod game_state;
mod legal_actions;
mod lobby;
mod mana;
#[cfg(test)]
mod scenarios;

pub use actions::{
    ability_index, announced_x, auto_pass_mode, cast_way, mode_index, object_id, object_ids,
};
pub use cards::{card_data, implemented_cards_page, CardRecord};
pub use convert::{Convert, ConvertInto, TryConvert, TryConvertInto};
#[cfg(test)]
pub use game_state::game_state_output;
pub use game_state::{game_state_output_for_format, pending_decision_info};
#[cfg(test)]
pub use legal_actions::legal_action_info;
pub use legal_actions::legal_action_info_for;
pub use lobby::{deck_entries, entry_parts, sideboard_entries};

#[cfg(test)]
mod tests_actions;
#[cfg(test)]
mod tests_auto_pass_modes;
#[cfg(test)]
mod tests_awaiting_decision;
#[cfg(test)]
mod tests_card_sizes;
#[cfg(test)]
mod tests_cast_way;
#[cfg(test)]
mod tests_concession;
#[cfg(test)]
mod tests_counter_info;
#[cfg(test)]
mod tests_decision_source;
#[cfg(test)]
mod tests_decision_source_enters;
#[cfg(test)]
mod tests_effective;
#[cfg(test)]
mod tests_format;
#[cfg(test)]
mod tests_game_state;
#[cfg(test)]
mod tests_game_state_log;
#[cfg(test)]
mod tests_game_state_players;
#[cfg(test)]
mod tests_legal_actions;
#[cfg(test)]
mod tests_listed_choices;
#[cfg(test)]
mod tests_lobby;
#[cfg(test)]
mod tests_mana;
#[cfg(test)]
mod tests_support;
