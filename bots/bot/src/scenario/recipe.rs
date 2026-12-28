//! Recipes: openings written for one deck, whichever seat and matchup it
//! plays in. `bots/bot/scenarios/recipes.txt` lists them, and a game turns
//! one into a scenario for its matchup, its seat and an opening of the
//! other seat.
//!
//! The file is a list of sections. A recipe starts at its `recipe: <name>`
//! line and scripts the Storm seat:
//! 1. `deck: <preset>`, the deck of the scripted seat.
//! 2. `hand <slot>: <card>; <card>`, one line for each slot of the opening
//!    hand.
//! 3. `top <slot>: <card>; <card>`, one line for each top card of the
//!    library, the first line drawn first.
//! 4. `fill: <entry>; <entry>`, see `replay`.
//! 5. `turn <n>: <action>` steps, with `n` counting that seat's turns, and
//!    `takeover` lines between them.
//!
//! An opening starts at its `opening: <name>` line and scripts the other
//! seat of every recipe, with the same lines under the prefix `opponent `.
//! It has no `takeover` line. Two more lines say where it fits, and both
//! are optional:
//! 1. `opponent deck: <preset>`. An opening with none fits every deck.
//! 2. `opponent seat: play` or `opponent seat: draw`. An opening with none
//!    fits both seats.
//!
//! Slot names are shared by both seats of a game. A file in which an
//! opening and a recipe use the same name is an error.
//!
//! A section holds each of its `deck`, `seat` and `fill` lines once.

use mtg_bots_contract::vocab::Seat;
use mtg_engine::soak::{Deck, Matchup};

use crate::decks::deck_named;
use crate::scenario::text::{list, seat_named, set, split_pick, TextError, COMMENT, KEY_SEPARATOR};
use crate::scenario::{Deal, RecipeDeal, Scenario, SeatSlots, Slot, Step, WORD_SEPARATOR};
use crate::turns::game_turn;

const OPPONENT_PREFIX: &str = "opponent ";
/// What follows the first word of a key that has one word.
const NO_WORDS: &str = "";

mod key {
    pub const RECIPE: &str = "recipe";
    pub const OPENING: &str = "opening";
    pub const HAND: &str = "hand";
    pub const TOP: &str = "top";
    pub const TURN: &str = "turn";
    pub const DECK: &str = "deck";
    pub const SEAT: &str = "seat";
    pub const FILL: &str = "fill";
    pub const TAKEOVER: &str = "takeover";
}

/// The keys of the lines an opening holds once.
mod opening_key {
    pub const DECK: &str = "opponent deck";
    pub const SEAT: &str = "opponent seat";
    pub const FILL: &str = "opponent fill";
}

/// Which seat a section scripts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// The Storm seat.
    Recipe,
    /// The other seat.
    Opening,
}

impl Section {
    /// The key of a line of the section, as a recipe writes it.
    fn key(self, key: &str) -> Option<&str> {
        match self {
            Self::Recipe => Some(key),
            Self::Opening => key.strip_prefix(OPPONENT_PREFIX),
        }
    }

    /// The key of a line as the section writes it: `recipe` in a recipe
    /// and `opening` in an opening.
    fn written(self, recipe: &'static str, opening: &'static str) -> &'static str {
        match self {
            Self::Recipe => recipe,
            Self::Opening => opening,
        }
    }
}

/// What a line of a section sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Hand,
    Top,
    Turn,
    Deck,
    Seat,
    Fill,
}

impl Field {
    /// Whether the key has words after its first one: the slot's name of a
    /// `hand` or `top` key, and the turn's number of a `turn` key.
    fn takes_words(self) -> bool {
        matches!(self, Self::Hand | Self::Top | Self::Turn)
    }
}

/// The first word of each line's key.
const FIELDS: [(&str, Field); 6] = [
    (key::HAND, Field::Hand),
    (key::TOP, Field::Top),
    (key::TURN, Field::Turn),
    (key::DECK, Field::Deck),
    (key::SEAT, Field::Seat),
    (key::FILL, Field::Fill),
];

/// The field of `key` and the words after its first one.
fn field(key: &str) -> Option<(Field, &str)> {
    let (word, rest) = key.split_once(WORD_SEPARATOR).unwrap_or((key, NO_WORDS));
    FIELDS
        .iter()
        .find(|(name, _)| *name == word)
        .map(|(_, field)| (*field, rest))
}

/// A step of a scripted seat, on its turn `turn`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeatStep {
    pub turn: u32,
    pub action: String,
    pub pick: Option<usize>,
}

/// What a section scripts for its seat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Script {
    pub slots: SeatSlots,
    pub steps: Vec<SeatStep>,
    pub fill: Vec<String>,
}

impl Script {
    fn slot_names(&self) -> impl Iterator<Item = &str> {
        self.slots
            .hand
            .iter()
            .chain(&self.slots.library_top)
            .map(|slot| slot.name.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub name: String,
    /// The deck of the scripted seat.
    pub deck: Deck,
    pub script: Script,
    /// Each takeover point, as the steps of the recipe played before it.
    pub takeovers: Vec<usize>,
}

/// What the other seat of a recipe game does before the takeover.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub name: String,
    /// The deck the opening is written for. `None` fits every deck.
    pub deck: Option<Deck>,
    /// The seat the opening is written for. `None` fits both seats.
    pub seat: Option<Seat>,
    pub script: Script,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recipes {
    pub recipes: Vec<Recipe>,
    pub openings: Vec<Opening>,
}

impl Opening {
    /// Whether a seat that holds `deck` and sits in `seat` can play the
    /// opening.
    pub fn fits(&self, deck: Deck, seat: Seat) -> bool {
        self.deck.is_none_or(|fitting| fitting == deck)
            && self.seat.is_none_or(|fitting| fitting == seat)
    }
}

impl Recipes {
    /// The openings the other seat can play when it holds `deck` and sits
    /// in `seat`.
    pub fn openings_for(&self, deck: Deck, seat: Seat) -> Vec<&Opening> {
        self.openings
            .iter()
            .filter(|opening| opening.fits(deck, seat))
            .collect()
    }
}

fn deck_of(matchup: Matchup, seat: Seat) -> Deck {
    match seat {
        Seat::Play => matchup.first,
        Seat::Draw => matchup.second,
    }
}

fn steps_of(script: &Script, seat: Seat) -> Vec<Step> {
    script
        .steps
        .iter()
        .map(|step| Step {
            seat,
            turn: game_turn(seat, step.turn),
            action: step.action.clone(),
            pick: step.pick,
        })
        .collect()
}

impl Recipe {
    /// The seats of `matchup` that hold the recipe's deck.
    pub fn seats(&self, matchup: Matchup) -> Vec<Seat> {
        [Seat::Play, Seat::Draw]
            .into_iter()
            .filter(|seat| deck_of(matchup, *seat) == self.deck)
            .collect()
    }

    /// The deck of the other seat when `seat` of `matchup` is scripted.
    pub fn opponent_deck(matchup: Matchup, seat: Seat) -> Deck {
        deck_of(matchup, seat.opponent())
    }

    /// The recipe as a scenario of `matchup` with `seat` scripted and the
    /// other seat playing `opening`. The steps of both seats are in game
    /// turn order. A step of the opening after the recipe's last turn is
    /// left out, since the game takes over before it.
    pub fn scenario(&self, matchup: Matchup, seat: Seat, opening: &Opening) -> Scenario {
        let scripted = steps_of(&self.script, seat);
        let last_turn = scripted.last().map_or(0, |step| step.turn);
        let mut steps: Vec<Step> = steps_of(&opening.script, seat.opponent())
            .into_iter()
            .filter(|step| step.turn < last_turn)
            .chain(scripted)
            .collect();
        steps.sort_by_key(|step| step.turn);
        let positions: Vec<usize> = (0..steps.len())
            .filter(|position| steps[*position].seat == seat)
            .collect();
        let marked_takeovers = self
            .takeovers
            .iter()
            .map(|played| positions.get(*played).copied().unwrap_or(steps.len()))
            .collect();
        let mut fill = [vec![], vec![]];
        fill[seat.index()].clone_from(&self.script.fill);
        fill[seat.opponent().index()].clone_from(&opening.script.fill);
        let mut deal = RecipeDeal::default();
        deal.seats[seat.index()] = self.script.slots.clone();
        deal.seats[seat.opponent().index()] = opening.script.slots.clone();
        Scenario {
            name: self.name.clone(),
            opponent_opening: Some(opening.name.clone()),
            matchup,
            storm_seat: seat,
            deal: Deal::Recipe(deal),
            steps,
            marked_takeovers,
            fill,
        }
    }
}

/// A section of the file as its lines are read.
struct Draft {
    name: String,
    section: Section,
    deck: Option<Deck>,
    seat: Option<Seat>,
    slots: SeatSlots,
    steps: Vec<SeatStep>,
    fill: Option<Vec<String>>,
    takeovers: Vec<usize>,
}

impl Draft {
    fn new(name: &str, section: Section) -> Self {
        Self {
            name: name.to_owned(),
            section,
            deck: None,
            seat: None,
            slots: SeatSlots::default(),
            steps: vec![],
            fill: None,
            takeovers: vec![],
        }
    }

    fn read(&mut self, line: usize, key: &str, value: &str) -> Result<bool, TextError> {
        let Some((field, rest)) = self.section.key(key).and_then(field) else {
            return Ok(false);
        };
        if field.takes_words() == rest.is_empty() {
            return Ok(false);
        }
        let slot = || Slot {
            name: rest.to_owned(),
            cards: list(value),
        };
        match field {
            Field::Hand => self.slots.hand.push(slot()),
            Field::Top => self.slots.library_top.push(slot()),
            Field::Turn => {
                let (action, pick) = split_pick(line, value)?;
                let Ok(turn) = rest.parse() else {
                    return Ok(false);
                };
                self.steps.push(SeatStep {
                    turn,
                    action: action.to_owned(),
                    pick,
                });
            }
            Field::Deck => {
                let deck = deck_named(value).ok_or_else(|| TextError::Deck {
                    line,
                    deck: value.to_owned(),
                })?;
                let key = self.section.written(key::DECK, opening_key::DECK);
                set(&mut self.deck, deck, line, key)?;
            }
            Field::Seat if self.section == Section::Recipe => return Ok(false),
            Field::Seat => {
                let seat = seat_named(line, value)?;
                set(&mut self.seat, seat, line, opening_key::SEAT)?;
            }
            Field::Fill => {
                let key = self.section.written(key::FILL, opening_key::FILL);
                set(&mut self.fill, list(value), line, key)?;
            }
        }
        Ok(true)
    }

    fn finish(self, recipes: &mut Recipes) -> Result<(), TextError> {
        let script = Script {
            slots: self.slots,
            steps: self.steps,
            fill: self.fill.unwrap_or_default(),
        };
        match self.section {
            Section::Recipe => {
                if script.steps.is_empty() {
                    return Err(TextError::NoSteps);
                }
                if self.takeovers.is_empty() {
                    return Err(TextError::Missing(key::TAKEOVER));
                }
                recipes.recipes.push(Recipe {
                    name: self.name,
                    deck: self.deck.ok_or(TextError::Missing(key::DECK))?,
                    script,
                    takeovers: self.takeovers,
                });
            }
            Section::Opening => recipes.openings.push(Opening {
                name: self.name,
                deck: self.deck,
                seat: self.seat,
                script,
            }),
        }
        Ok(())
    }
}

/// Fails on a slot name that a recipe and an opening both use. A game
/// replaces `{slot}` by name in the steps of both seats. A name in both
/// sections would put the card of one seat into a step of the other seat.
fn check_slot_names(recipes: &Recipes) -> Result<(), TextError> {
    let shared = recipes.recipes.iter().find_map(|recipe| {
        recipes.openings.iter().find_map(|opening| {
            recipe
                .script
                .slot_names()
                .find(|slot| opening.script.slot_names().any(|other| other == *slot))
                .map(|slot| TextError::SharedSlot {
                    slot: slot.to_owned(),
                    recipe: recipe.name.clone(),
                    opening: opening.name.clone(),
                })
        })
    });
    shared.map_or(Ok(()), Err)
}

/// Reads a recipe file.
pub fn parse(text: &str) -> Result<Recipes, TextError> {
    let mut recipes = Recipes::default();
    let mut draft: Option<Draft> = None;
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let content = raw.trim();
        if content.is_empty() || content.starts_with(COMMENT) {
            continue;
        }
        let bad = || TextError::Line {
            line,
            text: content.to_owned(),
        };
        let pair = content.split_once(KEY_SEPARATOR);
        let section = match pair {
            Some((key::RECIPE, name)) => Some(Draft::new(name.trim(), Section::Recipe)),
            Some((key::OPENING, name)) => Some(Draft::new(name.trim(), Section::Opening)),
            _ => None,
        };
        if let Some(section) = section {
            if let Some(done) = draft.replace(section) {
                done.finish(&mut recipes)?;
            }
            continue;
        }
        let current = draft.as_mut().ok_or(TextError::Missing(key::RECIPE))?;
        if content == key::TAKEOVER && current.section == Section::Recipe {
            current.takeovers.push(current.steps.len());
            continue;
        }
        let (key, value) = pair.ok_or_else(bad)?;
        if !current.read(line, key, value.trim())? {
            return Err(bad());
        }
    }
    if let Some(done) = draft {
        done.finish(&mut recipes)?;
    }
    check_slot_names(&recipes)?;
    Ok(recipes)
}
