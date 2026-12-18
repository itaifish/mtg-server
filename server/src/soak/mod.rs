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
mod env;
mod failure;
mod guests;
mod invariants;
mod legal_sets;
mod mana;
mod matchup;
mod modal_sources;
mod opening_hand;
mod pregame;
mod related_targets;
mod runner;
mod sideboarding;
mod spectacle;
mod storm;
mod style;
mod summary;
mod sweepers;
mod trace;

mod tests_allosaurus_plan_bot;
mod tests_bot;
mod tests_bot_aimless;
mod tests_bot_announced_costs;
mod tests_bot_bridge_plan;
mod tests_bot_burn_palm;
mod tests_bot_chosen_type_mana;
mod tests_bot_fewest_targets;
mod tests_bot_grixis_looting;
mod tests_bot_locks;
mod tests_bot_mana_colors;
mod tests_bot_mana_pain;
mod tests_bot_modal_sources;
mod tests_bot_related_targets;
mod tests_bot_trample;
mod tests_capped_games;
mod tests_contract_ids;
mod tests_coverage;
mod tests_decisions;
mod tests_deck_stats;
mod tests_extended_bot;
mod tests_goose_sources;
mod tests_invariants;
mod tests_invariants_copies;
mod tests_legal_sets;
mod tests_legal_sets_attackers;
mod tests_legal_sets_bestow;
mod tests_matchup_lists;
mod tests_opening_hand;
mod tests_purposeful_bot;
mod tests_sideboarding;
mod tests_soak;
mod tests_soak_allosaurus;
mod tests_soak_allosaurus_legal_sets;
mod tests_soak_allosaurus_plan;
mod tests_soak_amulet;
mod tests_soak_belcher;
mod tests_soak_belcher_legal_sets;
mod tests_soak_belcher_plan;
mod tests_soak_blink;
mod tests_soak_burn;
mod tests_soak_burn_legal_sets;
mod tests_soak_control;
mod tests_soak_dimir;
mod tests_soak_domain;
mod tests_soak_domain_legal_sets;
mod tests_soak_eldrazi;
mod tests_soak_eldrazi_legal_sets;
mod tests_soak_esper;
mod tests_soak_esper_legal_sets;
mod tests_soak_goryos;
mod tests_soak_goryos_legal_sets;
mod tests_soak_grixis;
mod tests_soak_grixis_legal_sets;
mod tests_soak_legal_sets;
mod tests_soak_legal_sets_amulet;
mod tests_soak_living_end;
mod tests_soak_living_end_legal_sets;
mod tests_soak_locks;
mod tests_soak_matchup;
mod tests_soak_pairings;
mod tests_soak_ponza;
mod tests_soak_ponza_legal_sets;
mod tests_soak_prowess;
mod tests_soak_reanimator;
mod tests_soak_reanimator_legal_sets;
mod tests_soak_storm;
mod tests_soak_toolbox;
mod tests_soak_toolbox_legal_sets;
mod tests_soak_valakut;
mod tests_soak_valakut_legal_sets;
mod tests_stall;
mod tests_storm_splice;
mod tests_style_mix;
mod tests_support_trample;
mod tests_survivable_sources;
mod tests_sweepers;
mod tests_trace;
mod tests_turn_cap;
mod tests_unstated_rules;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

pub(crate) use bot::Bot;
pub(crate) use matchup::Matchup;
pub(crate) use matchup::{
    new_lobby, Lobby, ALLOSAURUS_MATCHUPS, AMULET_MATCHUPS, BELCHER_MATCHUPS, BLINK_MATCHUPS,
    BURN_MATCHUPS, CONTROL_MATCHUPS, DIMIR_MATCHUPS, DOMAIN_MATCHUPS, ELDRAZI_MATCHUPS,
    ESPER_MATCHUPS, GORYOS_MATCHUPS, GRIXIS_MATCHUPS, LIVING_END_MATCHUPS, MATCHUPS,
    PONZA_MATCHUPS, PROWESS_MATCHUPS, RAKDOS_MATCHUPS, REANIMATOR_MATCHUPS, STORM_MATCHUPS,
    TOOLBOX_MATCHUPS, VALAKUT_MATCHUPS,
};
pub(crate) use runner::TURN_CAP;

use runner::{play_traced, GameReport, Limits};
pub(crate) use style::Style;
use style::Styles;
use summary::Summary;

/// Plays `seeds_per_matchup` games of every matchup, seeds starting at
/// `first_seed`, spread over the machine's cores.
pub(crate) fn soak(
    first_seed: u64,
    seeds_per_matchup: u64,
    styles: Styles,
) -> (Summary, Vec<GameReport>) {
    soak_matchups(&MATCHUPS, first_seed, seeds_per_matchup, styles)
}

/// Plays `seeds_per_matchup` games of each of `matchups`, seeds starting at
/// `first_seed`, spread over the machine's cores.
pub(crate) fn soak_matchups(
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
pub(crate) fn play_games(
    games: &[(Matchup, u64)],
    styles: Styles,
    limits: Limits,
) -> Vec<GameReport> {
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
