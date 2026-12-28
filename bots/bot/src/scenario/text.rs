//! The file format of a line scenario: `key: value` header lines, then one
//! step per line. `#` starts a comment line.

use std::fmt::Write;

use mtg_bots_contract::vocab::{Seat, Vocabulary};
use mtg_engine::soak::{Deck, Matchup};
use thiserror::Error;

use crate::decks::deck_named;
use crate::scenario::{Deal, Scenario, Step, WORD_SEPARATOR};

pub const COMMENT: char = '#';
pub(crate) const KEY_SEPARATOR: &str = ": ";
const TURN_PREFIX: char = 't';
const PICK_PREFIX: &str = " #";
const LIST_SEPARATOR: &str = "; ";
const DEAL_SEED: &str = "seed";

mod key {
    pub const PLAY: &str = "play";
    pub const DRAW: &str = "draw";
    pub const STORM: &str = "storm";
    pub const DEAL: &str = "deal";
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextError {
    #[error("line {line}: {text:?} is neither `<key>: <value>` nor `t<turn> <seat>: <action>`")]
    Line { line: usize, text: String },
    #[error("line {line}: {deck:?} is not a preset deck")]
    Deck { line: usize, deck: String },
    #[error("line {line}: {seat:?} is not play or draw")]
    Seat { line: usize, seat: String },
    #[error("line {line}: {deal:?} is not `seed <number>`")]
    Deal { line: usize, deal: String },
    #[error("line {line}: the pick {pick:?} is not a number from 1")]
    Pick { line: usize, pick: String },
    #[error("line {line}: {key:?} is set twice")]
    Repeated { line: usize, key: &'static str },
    #[error("the slot {slot:?} is in the recipe {recipe:?} and in the opening {opening:?}")]
    SharedSlot {
        slot: String,
        recipe: String,
        opening: String,
    },
    #[error("the scenario has no {0:?} line")]
    Missing(&'static str),
    #[error("the scenario has no steps")]
    NoSteps,
}

#[derive(Default)]
struct Header {
    decks: [Option<Deck>; 2],
    storm_seat: Option<Seat>,
    deal: Option<Deal>,
}

pub(crate) fn seat_named(line: usize, text: &str) -> Result<Seat, TextError> {
    Seat::from_name(text).map_err(|_| TextError::Seat {
        line,
        seat: text.to_owned(),
    })
}

/// The entries of a `; ` separated list.
pub(crate) fn list(text: &str) -> Vec<String> {
    text.split(LIST_SEPARATOR)
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn set<T>(
    slot: &mut Option<T>,
    value: T,
    line: usize,
    key: &'static str,
) -> Result<(), TextError> {
    if slot.is_some() {
        return Err(TextError::Repeated { line, key });
    }
    *slot = Some(value);
    Ok(())
}

/// Splits the ` #<pick>` an action may end with from the action.
pub(crate) fn split_pick(line: usize, action: &str) -> Result<(&str, Option<usize>), TextError> {
    let Some((action, pick)) = action.rsplit_once(PICK_PREFIX) else {
        return Ok((action, None));
    };
    let number = pick
        .parse()
        .ok()
        .filter(|number| *number >= 1)
        .ok_or_else(|| TextError::Pick {
            line,
            pick: pick.to_owned(),
        })?;
    Ok((action, Some(number)))
}

/// The step of a `t<turn> <seat>: <action>` line, or `None` when the line
/// does not start with a turn.
fn step(line: usize, text: &str) -> Result<Option<Step>, TextError> {
    let Some((head, action)) = text.split_once(KEY_SEPARATOR) else {
        return Ok(None);
    };
    let Some((turn, seat_name)) = head.split_once(WORD_SEPARATOR) else {
        return Ok(None);
    };
    let Some(turn) = turn
        .strip_prefix(TURN_PREFIX)
        .and_then(|number| number.parse().ok())
    else {
        return Ok(None);
    };
    let (action, pick) = split_pick(line, action)?;
    Ok(Some(Step {
        seat: seat_named(line, seat_name)?,
        turn,
        action: action.to_owned(),
        pick,
    }))
}

/// The deal of a `seed <number>` value.
fn seeded(value: &str) -> Option<Deal> {
    let (kind, seed) = value.split_once(WORD_SEPARATOR)?;
    let seed = seed.parse().ok()?;
    (kind == DEAL_SEED).then_some(Deal::Seed(seed))
}

impl Header {
    fn read(&mut self, line: usize, key: &str, value: &str) -> Result<bool, TextError> {
        let deck = || {
            deck_named(value).ok_or_else(|| TextError::Deck {
                line,
                deck: value.to_owned(),
            })
        };
        match key {
            key::PLAY => set(
                &mut self.decks[Seat::Play.index()],
                deck()?,
                line,
                key::PLAY,
            )?,
            key::DRAW => set(
                &mut self.decks[Seat::Draw.index()],
                deck()?,
                line,
                key::DRAW,
            )?,
            key::STORM => set(
                &mut self.storm_seat,
                seat_named(line, value)?,
                line,
                key::STORM,
            )?,
            key::DEAL => {
                let deal = seeded(value).ok_or_else(|| TextError::Deal {
                    line,
                    deal: value.to_owned(),
                })?;
                set(&mut self.deal, deal, line, key::DEAL)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

/// Reads a scenario file. `name` is the file name without its extension.
pub fn parse(name: &str, text: &str) -> Result<Scenario, TextError> {
    let mut header = Header::default();
    let mut steps = vec![];
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let content = raw.trim();
        if content.is_empty() || content.starts_with(COMMENT) {
            continue;
        }
        if let Some(step) = step(line, content)? {
            steps.push(step);
            continue;
        }
        let known = match content.split_once(KEY_SEPARATOR) {
            Some((key, value)) => header.read(line, key, value.trim())?,
            None => false,
        };
        if !known {
            return Err(TextError::Line {
                line,
                text: content.to_owned(),
            });
        }
    }
    if steps.is_empty() {
        return Err(TextError::NoSteps);
    }
    let deal = header.deal.ok_or(TextError::Missing(key::DEAL))?;
    let [first, second] = header.decks;
    Ok(Scenario {
        name: name.to_owned(),
        opponent_opening: None,
        matchup: Matchup {
            first: first.ok_or(TextError::Missing(key::PLAY))?,
            second: second.ok_or(TextError::Missing(key::DRAW))?,
        },
        storm_seat: header.storm_seat.ok_or(TextError::Missing(key::STORM))?,
        deal,
        steps,
        marked_takeovers: vec![],
        fill: [vec![], vec![]],
    })
}

fn header_line(key: &str, value: &str) -> String {
    format!("{key}{KEY_SEPARATOR}{value}")
}

/// Writes a line scenario as `parse` reads it, under `comment` lines.
pub fn render(scenario: &Scenario, comment: &[String]) -> String {
    let mut lines: Vec<String> = comment
        .iter()
        .map(|text| format!("{COMMENT} {text}"))
        .collect();
    lines.push(header_line(key::PLAY, scenario.matchup.first.preset_id()));
    lines.push(header_line(key::DRAW, scenario.matchup.second.preset_id()));
    lines.push(header_line(key::STORM, scenario.storm_seat.name()));
    if let Some(seed) = scenario.fixed_seed() {
        let deal = format!("{DEAL_SEED}{WORD_SEPARATOR}{seed}");
        lines.push(header_line(key::DEAL, &deal));
    }
    lines.push(String::new());
    for step in &scenario.steps {
        lines.push(format!(
            "{TURN_PREFIX}{} {}{KEY_SEPARATOR}{}{}",
            step.turn,
            step.seat.name(),
            step.action,
            pick_suffix(step.pick)
        ));
    }
    let mut out = String::new();
    for line in lines {
        writeln!(out, "{line}").expect("writing to a string cannot fail");
    }
    out
}

/// The ` #<pick>` that ends a step with a pick.
fn pick_suffix(pick: Option<usize>) -> String {
    pick.map(|pick| format!("{PICK_PREFIX}{pick}"))
        .unwrap_or_default()
}
