use std::collections::BTreeMap;
use std::env;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use mtg_bot::decks::experiment_cells;
use mtg_bot::scenario::deal::{deal, Dealt};
use mtg_bot::scenario::recipe::{Recipe, Recipes};
use mtg_bot::scenario::replay::play;
use mtg_bot::scenario::set::recipes;
use mtg_bot::scenario::{Scenario, OPENING_HAND};
use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::game::card::ObjectId;
use mtg_env::{preset_lists, Env, EnvConfig, SeatList};

/// The seeds each recipe is dealt and replayed from.
const SEEDS: u64 = 200;
const SEEDS_VARIABLE: &str = "MTG_RECIPE_SEEDS";
/// The first seeds of each recipe stop at every takeover point, and are
/// compared with a game dealt from the seed alone. The later seeds stop at
/// the last takeover point, which plays every step.
const THOROUGH_SEEDS: u64 = 24;
/// More threads than this spend their time waiting on the allocator.
const THREADS: usize = 4;

fn seeds() -> u64 {
    env::var(SEEDS_VARIABLE)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(SEEDS)
}

/// Every scenario a recipe turns into over the Experiment 1 seat-cells and
/// the openings of the other seat.
fn variants(all: &Recipes, recipe: &Recipe) -> Vec<Scenario> {
    experiment_cells()
        .into_iter()
        .flat_map(|cell| recipe.seats(cell).into_iter().map(move |seat| (cell, seat)))
        .flat_map(|(cell, seat)| {
            all.openings_for(Recipe::opponent_deck(cell, seat), seat.opponent())
                .into_iter()
                .map(move |opening| recipe.scenario(cell, seat, opening))
        })
        .collect()
}

fn names(env: &Env, cards: impl IntoIterator<Item = ObjectId>) -> Vec<String> {
    cards
        .into_iter()
        .map(|id| env.starting_state().objects[&id].definition.name.clone())
        .collect()
}

/// The hand, then the library from the top down, that `seat` starts the
/// game with.
fn zones(env: &Env, seat: Seat) -> (Vec<String>, Vec<String>) {
    let zones = &env.starting_state().player_zones[env.player_id(seat)];
    (
        names(env, zones.hand.iter().copied()),
        names(env, zones.library.iter().rev().copied()),
    )
}

fn tally(cards: &[String]) -> BTreeMap<&str, usize> {
    let mut counts = BTreeMap::new();
    for card in cards {
        *counts.entry(card.as_str()).or_default() += 1;
    }
    counts
}

/// The main deck of `list` by card name.
fn main_deck(list: &SeatList) -> BTreeMap<&str, usize> {
    list.main
        .iter()
        .map(|entry| (entry.card_name.as_str(), entry.count as usize))
        .collect()
}

/// The deal is legal: a seat with slots holds `OPENING_HAND` cards with the
/// card of each hand slot among them, the cards of its top slots on its
/// library in order, and its main deck in hand and library together.
fn check_deal(scenario: &Scenario, dealt: &Dealt, label: &str) {
    let recipe = scenario.recipe_deal().expect("a recipe deal");
    let lists = preset_lists(scenario.matchup);
    let mut picks = dealt.picks.iter();
    for seat in Seat::ALL {
        let slots = &recipe.seats[seat.index()];
        if slots.is_empty() {
            continue;
        }
        let (hand, library) = zones(&dealt.env, *seat);
        assert_eq!(hand.len(), OPENING_HAND, "{label}");
        assert_eq!(
            tally(&[hand.as_slice(), library.as_slice()].concat()),
            main_deck(&lists[seat.index()]),
            "{label}: the {} seat holds its main deck",
            seat.name()
        );
        let mut left = hand.clone();
        for slot in &slots.hand {
            let (name, card) = picks.next().expect("a pick for each hand slot");
            assert_eq!(name, &slot.name, "{label}");
            assert!(
                slot.cards.contains(card),
                "{label}: {card} is not in {name}"
            );
            let position = left
                .iter()
                .position(|held| held == card)
                .unwrap_or_else(|| panic!("{label}: the hand holds no {card} for {name}"));
            left.swap_remove(position);
        }
        for (slot, on_top) in slots.library_top.iter().zip(&library) {
            let (name, card) = picks.next().expect("a pick for each top slot");
            assert_eq!(name, &slot.name, "{label}");
            assert_eq!(on_top, card, "{label}: {name} is on the library");
        }
    }
    assert_eq!(picks.next(), None, "{label}");
}

/// A seat with no slot is dealt as in a game from the seed alone.
fn check_other_seat(scenario: &Scenario, dealt: &Dealt, seed: u64, config: &EnvConfig) {
    let recipe = scenario.recipe_deal().expect("a recipe deal");
    let plain = Env::new(&preset_lists(scenario.matchup), seed, config).expect("the game deals");
    for seat in Seat::ALL {
        if recipe.seats[seat.index()].is_empty() {
            assert_eq!(zones(&dealt.env, *seat), zones(&plain, *seat));
        }
    }
}

/// What fails when `scenario` is dealt from `seed` and replayed.
fn replay_failures(scenario: &Scenario, seed: u64, config: &EnvConfig) -> Vec<String> {
    let label = format!(
        "{} against {:?} seed {seed} {}",
        scenario.name,
        scenario.opponent_opening,
        scenario.storm_seat.name()
    );
    let dealt = deal(scenario, seed, config).unwrap_or_else(|error| panic!("{label}: {error}"));
    check_deal(scenario, &dealt, &label);
    let mut takeovers = scenario.takeovers();
    if seed < THOROUGH_SEEDS {
        check_other_seat(scenario, &dealt, seed, config);
    } else {
        takeovers = takeovers.split_off(takeovers.len() - 1);
    }
    takeovers
        .into_iter()
        .filter_map(|takeover| match play(scenario, dealt.clone(), takeover) {
            Ok(env) => {
                assert_eq!(env.to_act(), Some(scenario.storm_seat), "{label}");
                assert_eq!(env.outcome(), None, "{label}");
                None
            }
            Err(error) => Some(format!("{label} takeover {takeover}: {error}")),
        })
        .collect()
}

#[test]
fn every_recipe_takes_over_after_its_first_step_or_its_last() {
    let all = recipes().expect("the recipe file parses");
    for recipe in &all.recipes {
        let after_first_land = 1;
        let after_every_step = recipe.script.steps.len();
        assert_eq!(
            recipe.takeovers,
            [after_first_land, after_every_step],
            "{}",
            recipe.name
        );
    }
}

#[test]
fn every_recipe_deals_a_legal_hand_and_replays_its_opening() {
    let config = EnvConfig::default();
    let all = recipes().expect("the recipe file parses");
    assert!(!all.recipes.is_empty());
    let jobs: Vec<(Scenario, u64)> = all
        .recipes
        .iter()
        .flat_map(|recipe| {
            let variants = variants(&all, recipe);
            assert!(!variants.is_empty(), "{} fits no seat-cell", recipe.name);
            (0..seeds())
                .map(|seed| (variants[seed as usize % variants.len()].clone(), seed))
                .collect::<Vec<_>>()
        })
        .collect();
    let next = AtomicUsize::new(0);
    let failures: Vec<String> = thread::scope(|scope| {
        let workers: Vec<_> = (0..THREADS)
            .map(|_| {
                scope.spawn(|| {
                    let mut failures = vec![];
                    while let Some((scenario, seed)) =
                        jobs.get(next.fetch_add(1, Ordering::Relaxed))
                    {
                        failures.extend(replay_failures(scenario, *seed, &config));
                    }
                    failures
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("a worker does not panic"))
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
