use std::collections::{BTreeMap, BTreeSet};

use super::env;
use super::matchup::{Deck, Matchup, FIRST_SEAT, SECOND_SEAT};
use super::runner::{play_observed, EndCause, GameReport, Limits, Outcome};
use super::style::Styles;
use super::{spread, BELCHER_MATCHUPS};
use crate::game::card::ObjectId;
use crate::game::stack::StackEntryKind;
use crate::game::state::GameState;

const SEEDS_PER_MATCHUP: u64 = 60;
const FIRST_SEED: u64 = 1;
const PERCENT: f64 = 100.0;
/// The report groups the turns the combo assembled on by this many.
const TURN_BUCKET: u32 = 4;

/// The cards whose casts the plan report counts.
const TRACKED_SPELLS: [&str; 9] = [
    "Goblin Charbelcher",
    "Whir of Invention",
    "Lotus Bloom",
    "Tameshi, Reality Architect",
    "Thundertrap Trainer",
    "Fallaji Archaeologist",
    "Sea Gate Restoration",
    "Waterlogged Teachings",
    "Suppression Ray",
];

/// The permanent the combo needs on the battlefield.
const PAYOFFS: [&str; 1] = ["Goblin Charbelcher"];
/// The ability the report counts the activations of.
const BELCHER: &str = "Goblin Charbelcher";

#[derive(Debug, Default)]
struct PlanGame {
    casts: BTreeMap<&'static str, u32>,
    seen_spells: BTreeSet<(u32, ObjectId)>,
    assembled_on: Option<u32>,
    belches: BTreeSet<ObjectId>,
}

impl PlanGame {
    fn observe(&mut self, state: &GameState, seat: &str) {
        for entry in state.stack.entries() {
            if let StackEntryKind::Ability { source_id, .. } = &entry.kind {
                let is_belch = entry.controller == seat
                    && state
                        .objects
                        .get(source_id)
                        .is_some_and(|card| card.definition.name == BELCHER);
                if is_belch {
                    self.belches.insert(entry.id);
                }
            }
            let StackEntryKind::Spell { object_id } = entry.kind else {
                continue;
            };
            if entry.controller != seat || !self.seen_spells.insert((state.turn_number, object_id))
            {
                continue;
            }
            let Some(card) = state.objects.get(&object_id) else {
                continue;
            };
            if let Some(name) = TRACKED_SPELLS
                .iter()
                .find(|name| **name == card.definition.name)
            {
                *self.casts.entry(name).or_default() += 1;
            }
        }
        if self.assembled_on.is_some() {
            return;
        }
        let assembled = state.battlefield.iter().any(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                card.controller.as_deref() == Some(seat)
                    && PAYOFFS.contains(&card.definition.name.as_str())
            })
        });
        if assembled {
            self.assembled_on = Some(state.turn_number);
        }
    }
}

fn belcher_seat(matchup: Matchup) -> &'static str {
    if matchup.first == Deck::LandlessBelcher {
        FIRST_SEAT
    } else {
        SECOND_SEAT
    }
}

fn opponent(matchup: Matchup) -> Deck {
    if matchup.first == Deck::LandlessBelcher {
        matchup.second
    } else {
        matchup.first
    }
}

fn play_tracked(matchup: Matchup, seed: u64, styles: Styles) -> (GameReport, PlanGame) {
    let seat = belcher_seat(matchup);
    let mut plan = PlanGame::default();
    let report = play_observed(
        matchup,
        seed,
        styles.of_seed(seed),
        Limits::default(),
        None,
        &mut |state, _| plan.observe(state, seat),
    );
    (report, plan)
}

fn share(count: u32, games: u32) -> f64 {
    PERCENT * f64::from(count) / f64::from(games.max(1))
}

/// Run with `cargo test --release -- --ignored belcher_plan_report --nocapture`.
#[test]
#[ignore = "plays 2040 games; run in release"]
fn belcher_plan_report() {
    let seeds = env::number_or(env::SEEDS, SEEDS_PER_MATCHUP);
    let first = env::number_or(env::FIRST_SEED, FIRST_SEED);
    let styles = env::styles();
    let matchups: Vec<Matchup> = BELCHER_MATCHUPS
        .iter()
        .copied()
        .filter(|matchup| matchup.first != matchup.second)
        .collect();
    let games: Vec<(Matchup, u64)> = matchups
        .iter()
        .flat_map(|matchup| (first..first + seeds).map(move |seed| (*matchup, seed)))
        .collect();
    let results = spread(&games, |matchup, seed| play_tracked(matchup, seed, styles));
    let mut by_opponent: BTreeMap<Deck, (u32, u32)> = BTreeMap::new();
    let mut casts: BTreeMap<&str, u32> = BTreeMap::new();
    let mut assembled = 0;
    let mut assembled_turns = 0;
    let mut assembled_by_turn: BTreeMap<u32, u32> = BTreeMap::new();
    let mut belches = 0;
    let mut wins = 0;
    let mut failures = 0;
    let mut losses: BTreeMap<EndCause, u32> = BTreeMap::new();
    for (report, plan) in &results {
        let seat = belcher_seat(report.matchup);
        let won = matches!(&report.outcome, Outcome::Won { seat: winner } if winner == seat);
        failures += u32::from(matches!(report.outcome, Outcome::Failed(_)));
        let entry = by_opponent.entry(opponent(report.matchup)).or_default();
        entry.0 += u32::from(won);
        entry.1 += 1;
        wins += u32::from(won);
        let lost = matches!(&report.outcome, Outcome::Won { seat: winner } if winner != seat);
        if let (true, Some(cause)) = (lost, report.end) {
            *losses.entry(cause).or_default() += 1;
        }
        belches += u32::try_from(plan.belches.len()).unwrap_or(u32::MAX);
        for (name, count) in &plan.casts {
            *casts.entry(name).or_default() += count;
        }
        if let Some(turn) = plan.assembled_on {
            assembled += 1;
            assembled_turns += turn;
            *assembled_by_turn
                .entry((turn - 1) / TURN_BUCKET * TURN_BUCKET + 1)
                .or_default() += 1;
        }
    }
    let total = u32::try_from(results.len()).unwrap_or(u32::MAX);
    println!(
        "belcher: {total} games, won {wins} ({:.1}%), {failures} failed",
        share(wins, total)
    );
    println!("  losses by cause: {losses:?}");
    for (deck, (won, played)) in &by_opponent {
        println!(
            "  vs {:<14} {won:>3}/{played:<3} {:.1}%",
            deck.name(),
            share(*won, *played)
        );
    }
    println!(
        "  Charbelcher out in {assembled} games ({:.1}%), mean game turn {:.1}",
        share(assembled, total),
        f64::from(assembled_turns) / f64::from(assembled.max(1))
    );
    let buckets: Vec<String> = assembled_by_turn
        .iter()
        .map(|(start, count)| format!("{start}-{}: {count}", start + TURN_BUCKET - 1))
        .collect();
    println!("  assembled by game turn: {}", buckets.join(", "));
    println!("  {BELCHER} activations: {belches}");
    for name in TRACKED_SPELLS {
        let count = casts.get(name).copied().unwrap_or_default();
        println!(
            "  {name:<26} {count:>5} casts, {:.2} a game",
            f64::from(count) / f64::from(total.max(1))
        );
    }
    assert_eq!(failures, 0);
}
