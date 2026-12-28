//! Which self-play games start from a scenario, and the scenario, the seat,
//! the opening and the takeover point of each. Every draw hashes the parts
//! that name the game, so the scenario games of an actor repeat with its
//! schedule.

use std::sync::Arc;

use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::Matchup;
use thiserror::Error;

use crate::scenario::recipe::{Recipe, Recipes};
use crate::scenario::Scenario;
use crate::seeds::{domain, index, uniform};

/// The share of scenario games that start from a recipe when the actor has
/// both recipes and line scenarios. The rest start from a line scenario.
pub const RECIPE_SHARE: f64 = 0.8;
/// The salts that separate the draws of a scenario game.
const KIND_PICK: &[u8] = b"kind-pick";
const SCENARIO_PICK: &[u8] = b"scenario-pick";
const SEAT_PICK: &[u8] = b"seat-pick";
const OPENING_PICK: &[u8] = b"opening-pick";
const TAKEOVER_PICK: &[u8] = b"takeover-pick";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DrawError {
    #[error("the scenario share is not a number from 0 to 1")]
    Share,
    #[error("no scenario fits the actor's seat-cells")]
    NoScenario,
    #[error("only a self-play actor plays scenario games")]
    Mode,
}

/// A seat that can play a recipe.
#[derive(Debug, Clone)]
struct RecipeSeat {
    cell: Matchup,
    seat: Seat,
    /// The positions in `Recipes::openings` of the openings the other seat
    /// can play.
    openings: Vec<usize>,
}

/// A recipe the actor's seat-cells can play.
#[derive(Debug, Clone)]
struct Playable {
    /// The recipe's position in `Recipes::recipes`.
    recipe: usize,
    seats: Vec<RecipeSeat>,
}

/// The scenario games of a self-play actor.
#[derive(Debug, Clone, Default)]
pub struct ScenarioDraw {
    /// The chance that a game starts from a scenario.
    share: f64,
    lines: Vec<Arc<Scenario>>,
    recipes: Recipes,
    playable: Vec<Playable>,
}

impl ScenarioDraw {
    /// Keeps the line scenarios of the seat-cells `cells`, and the recipes
    /// whose deck those cells hold. A share above 0 needs at least one.
    pub fn new(
        share: f64,
        lines: Vec<Arc<Scenario>>,
        recipes: Recipes,
        cells: &[Matchup],
    ) -> Result<Self, DrawError> {
        if !(0.0..=1.0).contains(&share) {
            return Err(DrawError::Share);
        }
        let lines: Vec<Arc<Scenario>> = lines
            .into_iter()
            .filter(|scenario| cells.contains(&scenario.matchup))
            .collect();
        let seats_of = |recipe: &Recipe| -> Vec<RecipeSeat> {
            cells
                .iter()
                .flat_map(|cell| recipe.seats(*cell).into_iter().map(|seat| (*cell, seat)))
                .map(|(cell, seat)| {
                    let deck = Recipe::opponent_deck(cell, seat);
                    let openings = (0..recipes.openings.len())
                        .filter(|position| recipes.openings[*position].fits(deck, seat.opponent()))
                        .collect();
                    RecipeSeat {
                        cell,
                        seat,
                        openings,
                    }
                })
                .filter(|seat| !seat.openings.is_empty())
                .collect()
        };
        let playable: Vec<Playable> = recipes
            .recipes
            .iter()
            .enumerate()
            .map(|(recipe, script)| Playable {
                recipe,
                seats: seats_of(script),
            })
            .filter(|playable| !playable.seats.is_empty())
            .collect();
        if share > 0.0 && lines.is_empty() && playable.is_empty() {
            return Err(DrawError::NoScenario);
        }
        Ok(Self {
            share,
            lines,
            recipes,
            playable,
        })
    }

    /// The recipe game that `salted` draws: a recipe, then a seat-cell and
    /// seat that hold its deck, then an opening of the other seat, each
    /// with the same chance.
    fn recipe<'a>(&self, salted: impl Fn(&'static [u8]) -> Vec<&'a [u8]>) -> Arc<Scenario> {
        let pick =
            |salt: &'static [u8], count: usize| index(domain::SCENARIO, &salted(salt), count);
        let playable = &self.playable[pick(SCENARIO_PICK, self.playable.len())];
        let seat = &playable.seats[pick(SEAT_PICK, playable.seats.len())];
        let opening = seat.openings[pick(OPENING_PICK, seat.openings.len())];
        Arc::new(self.recipes.recipes[playable.recipe].scenario(
            seat.cell,
            seat.seat,
            &self.recipes.openings[opening],
        ))
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    /// The scenario of the game that `parts` names, and the steps it plays
    /// before the takeover. `None` for a game that starts at its first
    /// decision.
    pub(crate) fn pick(&self, parts: &[&[u8]]) -> Option<(Arc<Scenario>, usize)> {
        if uniform(domain::SCENARIO, parts) >= self.share {
            return None;
        }
        let salted =
            |salt: &'static [u8]| -> Vec<&[u8]> { parts.iter().copied().chain([salt]).collect() };
        let recipe = match (self.lines.is_empty(), self.playable.is_empty()) {
            (true, true) => return None,
            (true, false) => true,
            (false, true) => false,
            (false, false) => uniform(domain::SCENARIO, &salted(KIND_PICK)) < RECIPE_SHARE,
        };
        let scenario = if recipe {
            self.recipe(salted)
        } else {
            self.lines[index(domain::SCENARIO, &salted(SCENARIO_PICK), self.lines.len())].clone()
        };
        let takeovers = scenario.takeovers();
        let takeover = *takeovers.get(index(
            domain::SCENARIO,
            &salted(TAKEOVER_PICK),
            takeovers.len().max(1),
        ))?;
        Some((scenario, takeover))
    }
}
