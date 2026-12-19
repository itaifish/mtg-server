use crate::engine::state_based;
use crate::engine::triggers::process_pending_triggers;
use crate::game::state::{Continuation, GameState};

pub(crate) mod ability_cost;
pub mod activate;
mod card_name;
pub mod cast;
mod choice;
pub mod combat;
pub(crate) mod concede;
mod creature_type;
mod effect_label;
pub mod etb;
mod land;
pub mod legality;
mod mana_ability;
pub(crate) mod mana_payment;
pub mod pregame;
mod priority;
mod resolve;
mod selector;
mod target_prompt;

pub use activate::activate_ability;
#[cfg(any(test, feature = "test-support"))]
pub use cast::cast_spell;
pub use cast::cast_spell_with;
pub use choice::{choose_trigger_targets, resolve_choice};
pub use concede::concede;
pub use effect_label::mana_side_effect_label;
pub use land::play_land;
pub(crate) use legality::validate_player;
#[cfg(any(test, feature = "test-support"))]
pub use mana_ability::activate_mana_ability;
pub(crate) use mana_ability::mana_ability_sacrifice_candidates;
pub use mana_ability::{activate_mana_ability_with_choice, SacrificeChoice};
pub(crate) use priority::process_auto_passes;
pub use priority::{pass_priority, set_auto_pass};

#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    #[error("player {0} not found")]
    PlayerNotFound(String),
    #[error("{0}")]
    Illegal(String),
    /// The rules allow the action, and the engine cannot perform it yet.
    #[error("{0} is not implemented")]
    Unimplemented(String),
}

/// CR 117.5: before a player would receive priority, state-based actions are
/// performed and the abilities that triggered go on the stack.
/// CR 616.1: a zone change or damage that waits on a replacement choice is
/// asked before anything else happens.
pub(crate) fn check_state_and_triggers(state: &mut GameState) {
    if state.ask_zone_change_choice(Continuation::default)
        || state.ask_damage_choice(Continuation::default)
    {
        return;
    }
    if state.pending_decision.is_none() {
        state.close_entry_before_priority();
    }
    state_based::check(state);
    if state.ask_zone_change_choice(Continuation::default) {
        return;
    }
    state
        .stack
        .remove_abilities_of_other_players(&state.living_turn_order);
    process_pending_triggers(state);
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_ability_cost;
#[cfg(test)]
mod tests_ability_descriptions;
#[cfg(test)]
mod tests_activate;
#[cfg(test)]
mod tests_activation_payment;
#[cfg(test)]
mod tests_auto_pass;
#[cfg(test)]
mod tests_card_name;
#[cfg(test)]
mod tests_cast;
#[cfg(test)]
mod tests_cast_costs;
#[cfg(test)]
mod tests_cast_ways;
#[cfg(test)]
mod tests_choice;
#[cfg(test)]
mod tests_concede;
#[cfg(test)]
mod tests_control_effects;
#[cfg(test)]
mod tests_control_rules;
#[cfg(test)]
mod tests_effect_label;
#[cfg(test)]
mod tests_effect_label_keywords;
#[cfg(test)]
mod tests_effect_sentences;
#[cfg(test)]
mod tests_effective;
#[cfg(test)]
mod tests_effects;
#[cfg(all(test, not(debug_assertions)))]
mod tests_entry_group_release;
#[cfg(test)]
mod tests_entry_groups;
#[cfg(test)]
mod tests_etb;
#[cfg(test)]
mod tests_extended_effects;
#[cfg(test)]
mod tests_extended_triggers;
#[cfg(test)]
mod tests_fizzle;
#[cfg(test)]
mod tests_fuse;
#[cfg(test)]
mod tests_imprint_prompt;
#[cfg(test)]
mod tests_improvise;
#[cfg(test)]
mod tests_land_abilities;
#[cfg(test)]
mod tests_land_play_log;
#[cfg(test)]
mod tests_legality;
#[cfg(test)]
mod tests_look;
#[cfg(test)]
mod tests_mana_ability;
#[cfg(test)]
mod tests_mana_payment;
#[cfg(test)]
mod tests_pass_until;
#[cfg(test)]
mod tests_pending_choice;
#[cfg(test)]
mod tests_priority;
#[cfg(test)]
mod tests_regenerate;
#[cfg(test)]
mod tests_replacement;
#[cfg(test)]
mod tests_replacement_choice;
#[cfg(test)]
mod tests_selector;
#[cfg(test)]
mod tests_spell_copies;
#[cfg(any(test, feature = "test-support"))]
pub mod tests_support;
#[cfg(test)]
mod tests_target_prompt;
#[cfg(test)]
mod tests_transform;
#[cfg(test)]
mod tests_triggered;
#[cfg(test)]
mod tests_unimplemented;
#[cfg(test)]
mod tests_ward;
#[cfg(test)]
mod tests_zone_while_choosing;
