//! The text of a candidate, as a scenario step names it.
//!
//! A description is the candidate's kind followed by what it points at:
//! 1. The kind, as `schema.json` names it, such as `cast_spell`.
//! 2. Each reference in order: the card name of an object as the deciding
//!    seat sees it, or `self` or `opponent` for a player. Two references are
//!    joined by `TO`.
//! 3. The card a candidate names without pointing at an object, such as a
//!    card Wish can fetch.
//! 4. The candidate's number when it is not 0: a mode, a chosen number or an
//!    order position. A `color` candidate writes the color's name instead.

use mtg_bots_contract::ids::{CardId, Tables};
use mtg_bots_contract::view::{Candidate, PublicView, Ref};
use mtg_bots_contract::vocab::{CandKind, Color, Vocabulary};

use crate::scenario::WORD_SEPARATOR;

const THIS_SEAT: &str = "self";
const THAT_SEAT: &str = "opponent";
/// An object the deciding seat cannot name, or a card with no table row.
const UNNAMED: &str = "unknown card";
const TO: &str = "->";

fn card_name(card: CardId) -> &'static str {
    Tables::embedded().cards.name(card).unwrap_or(UNNAMED)
}

fn reference(view: &PublicView, reference: Ref) -> &'static str {
    match reference {
        Ref::Player(seat) if seat == view.seat => THIS_SEAT,
        Ref::Player(_) => THAT_SEAT,
        Ref::Object(handle) => view
            .objects
            .iter()
            .find(|object| object.handle == handle)
            .map_or(UNNAMED, |object| card_name(object.card)),
    }
}

fn number(candidate: &Candidate) -> Option<String> {
    let index = candidate.values.index;
    if index == 0 {
        return None;
    }
    let color = u8::try_from(index)
        .ok()
        .filter(|_| candidate.kind == CandKind::Color)
        .and_then(|code| Color::from_code(code).ok());
    Some(color.map_or_else(|| index.to_string(), |color| color.name().to_owned()))
}

/// The description of `candidate` at a decision of the seat `view` belongs
/// to.
pub fn describe(view: &PublicView, candidate: &Candidate) -> String {
    let mut words = vec![candidate.kind.name().to_owned()];
    let refs: Vec<&str> = candidate
        .refs
        .iter()
        .flatten()
        .map(|target| reference(view, *target))
        .collect();
    if !refs.is_empty() {
        words.push(refs.join(&format!(" {TO} ")));
    }
    words.extend(candidate.card.map(|card| card_name(card).to_owned()));
    words.extend(number(candidate));
    words.join(WORD_SEPARATOR)
}
