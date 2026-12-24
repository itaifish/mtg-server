//! A seeded bot plays games of the frozen Modern decks through the real
//! action functions and checks the game state after every action.

mod allosaurus;
mod announced_costs;
mod bot;
mod bot_locks;
mod combat;
mod coverage;
mod coverage_totals;
mod decisions;
mod deck_stats;
#[cfg(test)]
mod env;
mod failure;
mod guests;
mod invariants;
#[cfg(test)]
mod legal_sets;
mod list_lobby;
mod mana;
mod matchup;
mod modal_sources;
mod opening_hand;
mod pregame;
mod related_targets;
mod renew;
mod runner;
mod sideboarding;
mod spectacle;
mod storm;
mod style;
mod summary;
mod sweepers;
mod trace;

#[cfg(test)]
mod card_modules;
#[cfg(test)]
mod card_rows;
#[cfg(test)]
mod module_words;
#[cfg(test)]
mod tests_allosaurus_plan_bot;
#[cfg(test)]
mod tests_bot;
#[cfg(test)]
mod tests_bot_aimless;
#[cfg(test)]
mod tests_bot_announced_costs;
#[cfg(test)]
mod tests_bot_bridge_plan;
#[cfg(test)]
mod tests_bot_burn_palm;
#[cfg(test)]
mod tests_bot_chosen_type_mana;
#[cfg(test)]
mod tests_bot_fewest_targets;
#[cfg(test)]
mod tests_bot_grixis_looting;
#[cfg(test)]
mod tests_bot_locks;
#[cfg(test)]
mod tests_bot_mana_colors;
#[cfg(test)]
mod tests_bot_mana_pain;
#[cfg(test)]
mod tests_bot_modal_sources;
#[cfg(test)]
mod tests_bot_related_targets;
#[cfg(test)]
mod tests_bot_trample;
#[cfg(test)]
mod tests_capped_games;
#[cfg(test)]
mod tests_card_features;
#[cfg(test)]
mod tests_card_parts;
#[cfg(test)]
mod tests_contract_ids;
#[cfg(test)]
mod tests_coverage;
#[cfg(test)]
mod tests_decisions;
#[cfg(test)]
mod tests_deck_stats;
#[cfg(test)]
mod tests_extended_bot;
#[cfg(test)]
mod tests_goose_sources;
#[cfg(test)]
mod tests_invariants;
#[cfg(test)]
mod tests_invariants_copies;
#[cfg(test)]
mod tests_legal_sets;
#[cfg(test)]
mod tests_legal_sets_attackers;
#[cfg(test)]
mod tests_legal_sets_bestow;
#[cfg(test)]
mod tests_list_lobby;
#[cfg(test)]
mod tests_matchup_lists;
#[cfg(test)]
mod tests_module_words;
#[cfg(test)]
mod tests_opening_hand;
#[cfg(test)]
mod tests_pregame_action;
#[cfg(test)]
mod tests_purposeful_bot;
#[cfg(test)]
mod tests_sideboarding;
#[cfg(test)]
mod tests_soak;
#[cfg(test)]
mod tests_soak_allosaurus;
#[cfg(test)]
mod tests_soak_allosaurus_legal_sets;
#[cfg(test)]
mod tests_soak_allosaurus_plan;
#[cfg(test)]
mod tests_soak_amulet;
#[cfg(test)]
mod tests_soak_belcher;
#[cfg(test)]
mod tests_soak_belcher_legal_sets;
#[cfg(test)]
mod tests_soak_belcher_plan;
#[cfg(test)]
mod tests_soak_blink;
#[cfg(test)]
mod tests_soak_burn;
#[cfg(test)]
mod tests_soak_burn_legal_sets;
#[cfg(test)]
mod tests_soak_control;
#[cfg(test)]
mod tests_soak_dimir;
#[cfg(test)]
mod tests_soak_domain;
#[cfg(test)]
mod tests_soak_domain_legal_sets;
#[cfg(test)]
mod tests_soak_eldrazi;
#[cfg(test)]
mod tests_soak_eldrazi_legal_sets;
#[cfg(test)]
mod tests_soak_esper;
#[cfg(test)]
mod tests_soak_esper_legal_sets;
#[cfg(test)]
mod tests_soak_goryos;
#[cfg(test)]
mod tests_soak_goryos_legal_sets;
#[cfg(test)]
mod tests_soak_grixis;
#[cfg(test)]
mod tests_soak_grixis_legal_sets;
#[cfg(test)]
mod tests_soak_legal_sets;
#[cfg(test)]
mod tests_soak_legal_sets_amulet;
#[cfg(test)]
mod tests_soak_living_end;
#[cfg(test)]
mod tests_soak_living_end_legal_sets;
#[cfg(test)]
mod tests_soak_locks;
#[cfg(test)]
mod tests_soak_matchup;
#[cfg(test)]
mod tests_soak_pairings;
#[cfg(test)]
mod tests_soak_ponza;
#[cfg(test)]
mod tests_soak_ponza_legal_sets;
#[cfg(test)]
mod tests_soak_prowess;
#[cfg(test)]
mod tests_soak_reanimator;
#[cfg(test)]
mod tests_soak_reanimator_legal_sets;
#[cfg(test)]
mod tests_soak_storm;
#[cfg(test)]
mod tests_soak_toolbox;
#[cfg(test)]
mod tests_soak_toolbox_legal_sets;
#[cfg(test)]
mod tests_soak_valakut;
#[cfg(test)]
mod tests_soak_valakut_legal_sets;
#[cfg(test)]
mod tests_stall;
#[cfg(test)]
mod tests_storm_splice;
#[cfg(test)]
mod tests_style_mix;
#[cfg(test)]
mod tests_support_trample;
#[cfg(test)]
mod tests_survivable_sources;
#[cfg(test)]
mod tests_sweepers;
#[cfg(test)]
mod tests_trace;
#[cfg(test)]
mod tests_turn_cap;
#[cfg(test)]
mod tests_unstated_rules;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub use bot::Bot;
pub use failure::Failure;
pub use list_lobby::{new_lobby_with_lists, ListLobbyError, SeatList, LIST_FORMAT};
pub use matchup::{
    new_lobby, Lobby, ALLOSAURUS_MATCHUPS, AMULET_MATCHUPS, BELCHER_MATCHUPS, BLINK_MATCHUPS,
    BURN_MATCHUPS, CONTROL_MATCHUPS, DIMIR_MATCHUPS, DOMAIN_MATCHUPS, ELDRAZI_MATCHUPS,
    ESPER_MATCHUPS, GORYOS_MATCHUPS, GRIXIS_MATCHUPS, LIVING_END_MATCHUPS, MATCHUPS,
    PONZA_MATCHUPS, PROWESS_MATCHUPS, RAKDOS_MATCHUPS, REANIMATOR_MATCHUPS, STORM_MATCHUPS,
    TOOLBOX_MATCHUPS, VALAKUT_MATCHUPS,
};
pub use matchup::{Deck, Matchup, DECK_NAMES};
pub use pregame::action_for as pregame_action_for;
pub use pregame::step as pregame_step;
pub use renew::renew_hidden_object_id;
pub use runner::TURN_CAP;

use runner::play_traced;
pub use runner::{GameReport, Limits};
pub use style::{Style, Styles};
pub use summary::Summary;

/// Plays `seeds_per_matchup` games of every matchup, seeds starting at
/// `first_seed`, spread over the machine's cores.
pub fn soak(first_seed: u64, seeds_per_matchup: u64, styles: Styles) -> (Summary, Vec<GameReport>) {
    soak_matchups(&MATCHUPS, first_seed, seeds_per_matchup, styles)
}

/// Plays `seeds_per_matchup` games of each of `matchups`, seeds starting at
/// `first_seed`, spread over the machine's cores.
pub fn soak_matchups(
    matchups: &[Matchup],
    first_seed: u64,
    seeds_per_matchup: u64,
    styles: Styles,
) -> (Summary, Vec<GameReport>) {
    let games: Vec<(Matchup, u64)> = matchups
        .iter()
        .flat_map(|matchup| {
            (first_seed..first_seed + seeds_per_matchup).map(move |seed| (*matchup, seed))
        })
        .collect();
    let reports = play_games(&games, styles, Limits::default());
    let mut summary = Summary::default();
    for report in &reports {
        summary.add(report);
    }
    (summary, reports)
}

/// Plays each of `games` up to `limits`, spread over the machine's cores.
/// Each game plays the style that `styles` gives its seed. The reports are
/// in matchup and seed order.
pub fn play_games(games: &[(Matchup, u64)], styles: Styles, limits: Limits) -> Vec<GameReport> {
    let mut reports = spread(games, |matchup, seed| {
        play_traced(matchup, seed, styles.of_seed(seed), limits, None)
    });
    reports.sort_by_key(|report| (report.matchup, report.seed));
    reports
}

/// Runs `play` for each of `games`, spread over the machine's cores. The
/// results are in the order the workers finished.
pub(crate) fn spread<T: Send>(
    games: &[(Matchup, u64)],
    play: impl Fn(Matchup, u64) -> T + Sync,
) -> Vec<T> {
    let workers = thread::available_parallelism().map_or(1, usize::from);
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut played = vec![];
                    while let Some((matchup, seed)) =
                        games.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        played.push(play(*matchup, *seed));
                    }
                    played
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().expect("a soak worker panicked"))
            .collect()
    })
}
