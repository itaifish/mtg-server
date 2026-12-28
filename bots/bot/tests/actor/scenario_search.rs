//! A search of one seat's decisions for a win by a game turn, while the
//! other seat plays a land each turn and passes. It is depth first and sees the library order and
//! the game's random stream, so the lines it finds are the ones this deal
//! allows, not the ones a player could count on.
//!
//! The search prunes:
//! 1. The seat acts only in its first main phase with an empty stack.
//! 2. On the last turn the seat does not pass in that phase.
//! 3. A choice that can name the other seat names nothing else.
//! 4. A color choice is red when red is offered.
//! 5. A choice among named cards keeps the cards of `USEFUL_WISHES`.
//! 6. Only the first `MANA_SOURCE_TRIES` mana sources are tried.
//! 7. A position reached twice is searched once.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use mtg_bot::scenario::replay::scripted;
use mtg_bot::scenario::Step;
use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::view::{Candidate, CandidateIndex, Ref};
use mtg_bots_contract::vocab::{CandKind, Color, DecisionKind, Seat, Vocabulary};
use mtg_engine::game::phases_and_steps::Phase;
use mtg_env::Env;

/// Payment choices mostly reorder the same mana.
const MANA_SOURCE_TRIES: usize = 2;
/// The cards Wish fetches in a kill before turn 3.
const USEFUL_WISHES: [&str; 2] = ["Grapeshot", "Past in Flames"];
/// What the passing seat takes, the first kind its decision offers. The
/// land play comes first, so a game that takes over and does not win meets
/// an opponent that has made its land drops.
const PASSING_KINDS: [CandKind; 6] = [
    CandKind::PlayLand,
    CandKind::PassPriority,
    CandKind::Keep,
    CandKind::No,
    CandKind::NoBlock,
    CandKind::Done,
];

pub enum Verdict {
    /// The steps of both seats up to the win.
    Kill(Vec<Step>),
    NoKill,
    /// The search visited `budget` positions first.
    Budget,
}

pub struct Search {
    seat: Seat,
    /// The last game turn the seat may win on.
    last_turn: u32,
    budget: u64,
    pub nodes: u64,
    seen: HashSet<u64>,
}

/// A hash of what decides the rest of the turn: the zones, the permanents
/// and their counters, the stack, life and mana, the turn's trackers, the
/// continuous effects, the pending decision, the position of the random
/// stream and the picks of the action being built.
fn key(env: &Env, prefix: &[Candidate]) -> u64 {
    let state = env.state();
    let mut hasher = DefaultHasher::new();
    format!("{prefix:?}").hash(&mut hasher);
    format!("{:?}", state.player_zones).hash(&mut hasher);
    for id in state.battlefield.iter().chain(&state.exile) {
        if let Some(card) = state.objects.get(id) {
            (id, card.tapped, format!("{:?}", card.counters)).hash(&mut hasher);
        }
    }
    let players: Vec<(i32, String)> = state
        .players
        .iter()
        .map(|player| (player.life_total, format!("{:?}", player.mana_pool)))
        .collect();
    format!(
        "{:?}{players:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}",
        state.stack,
        state.turn_trackers,
        state.continuous_effects,
        state.pending_decision,
        state.pending_triggers,
        state.phase,
        state.players_passed,
        state.lands_played_this_turn,
    )
    .hash(&mut hasher);
    state.rng.get_word_pos().hash(&mut hasher);
    hasher.finish()
}

fn passing_choice(candidates: &[Candidate]) -> usize {
    PASSING_KINDS
        .iter()
        .find_map(|kind| {
            candidates
                .iter()
                .position(|candidate| candidate.kind == *kind)
        })
        .unwrap_or(0)
}

fn is_useful_wish(card: CardId) -> bool {
    Tables::embedded()
        .cards
        .name(card)
        .is_some_and(|name| USEFUL_WISHES.contains(&name))
}

fn candidate(position: usize) -> CandidateIndex {
    CandidateIndex(u16::try_from(position).expect("a decision lists at most u16::MAX candidates"))
}

impl Search {
    pub fn new(seat: Seat, last_turn: u32, budget: u64) -> Self {
        Self {
            seat,
            last_turn,
            budget,
            nodes: 0,
            seen: HashSet::new(),
        }
    }

    fn of_kind(&self, env: &Env, kinds: &[CandKind]) -> Vec<usize> {
        let candidates = &env.legal(self.seat).candidates;
        (0..candidates.len())
            .filter(|position| kinds.contains(&candidates[*position].kind))
            .collect()
    }

    /// A choice among named cards keeps the useful wishes. Every other
    /// choice keeps all candidates.
    fn named_or_all(&self, env: &Env, all: Vec<usize>) -> Vec<usize> {
        let candidates = &env.legal(self.seat).candidates;
        if !all
            .iter()
            .any(|position| candidates[*position].card.is_some())
        {
            return all;
        }
        all.into_iter()
            .filter(|position| candidates[*position].card.is_some_and(is_useful_wish))
            .collect()
    }

    /// The candidates of the searching seat worth trying, in order.
    fn options(&self, env: &Env) -> Vec<usize> {
        let point = env.legal(self.seat);
        let all: Vec<usize> = (0..point.candidates.len()).collect();
        let state = env.state();
        match point.kind {
            DecisionKind::PriorityAction => {
                let active = state.active_player().id == env.player_id(self.seat);
                let acting =
                    active && state.phase == Phase::PrecombatMain && state.stack.is_empty();
                if !acting {
                    return self.of_kind(env, &[CandKind::PassPriority]);
                }
                if state.turn_number < self.last_turn {
                    return all;
                }
                all.into_iter()
                    .filter(|position| point.candidates[*position].kind != CandKind::PassPriority)
                    .collect()
            }
            DecisionKind::Target | DecisionKind::ChooseObjects => {
                let other = Some(Ref::Player(self.seat.opponent()));
                let at_other: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|position| point.candidates[*position].refs[0] == other)
                    .collect();
                if at_other.is_empty() {
                    self.named_or_all(env, all)
                } else {
                    at_other
                }
            }
            DecisionKind::ChooseColor => {
                let red = u32::from(Color::Red.code());
                let reds: Vec<usize> = all
                    .iter()
                    .copied()
                    .filter(|position| point.candidates[*position].values.index == red)
                    .collect();
                if reds.is_empty() {
                    all
                } else {
                    reds
                }
            }
            DecisionKind::Mulligan => self.of_kind(env, &[CandKind::Keep]),
            DecisionKind::ManaSource => all.into_iter().take(MANA_SOURCE_TRIES).collect(),
            _ => self.named_or_all(env, all),
        }
    }

    /// Searches from `env`, whose earlier steps are in `line`.
    pub fn run(&mut self, env: &Env, line: &mut Vec<Step>) -> Verdict {
        self.nodes += 1;
        if self.nodes > self.budget {
            return Verdict::Budget;
        }
        if let Some(outcome) = env.outcome() {
            return if outcome.winner == Some(self.seat) {
                Verdict::Kill(line.clone())
            } else {
                Verdict::NoKill
            };
        }
        if env.state().turn_number > self.last_turn {
            return Verdict::NoKill;
        }
        let Some(to_act) = env.to_act() else {
            return Verdict::NoKill;
        };
        let picks = if to_act == self.seat {
            if !self.seen.insert(key(env, &env.observe(self.seat).prefix)) {
                return Verdict::NoKill;
            }
            self.options(env)
        } else {
            vec![passing_choice(&env.legal(to_act).candidates)]
        };
        let mut hit_budget = false;
        for pick in picks {
            let choice = candidate(pick);
            let Some(step) = scripted(env, to_act, choice) else {
                continue;
            };
            let mut next = env.clone();
            if next.step(to_act, choice).is_err() {
                continue;
            }
            line.push(step);
            let verdict = self.run(&next, line);
            line.pop();
            match verdict {
                Verdict::Kill(found) => return Verdict::Kill(found),
                Verdict::Budget => hit_budget = true,
                Verdict::NoKill => {}
            }
            if self.nodes > self.budget {
                return Verdict::Budget;
            }
        }
        if hit_budget {
            Verdict::Budget
        } else {
            Verdict::NoKill
        }
    }
}
