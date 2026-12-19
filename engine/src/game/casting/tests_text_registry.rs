use std::collections::BTreeSet;

use super::{AlternativeCost, AlternativeCostKind};
use crate::cards::{card_by_name, registry_cards};
use crate::game::mana::Color;

const CLAUSE_SEPARATORS: [&str; 2] = [", ", ": "];
const DEBUG_MARKS: [char; 3] = ['(', '"', '_'];
const RIDER: &str = "Allosaurus Rider";
const TWO_GREEN_CARDS: usize = 2;

/// The kinds whose name is a word of the engine, not of any card.
const INTERNAL_KINDS: [AlternativeCostKind; 1] = [AlternativeCostKind::Pitch];

fn is_camel_case(word: &str) -> bool {
    word.chars()
        .zip(word.chars().skip(1))
        .any(|(first, second)| first.is_lowercase() && second.is_uppercase())
}

fn clauses(text: &str) -> Vec<String> {
    CLAUSE_SEPARATORS
        .iter()
        .fold(vec![text.to_string()], |parts, separator| {
            parts
                .iter()
                .flat_map(|part| part.split(separator).map(str::to_string))
                .collect()
        })
}

fn every_alternative_cost() -> Vec<(String, AlternativeCost)> {
    registry_cards()
        .iter()
        .flat_map(|card| {
            card.casting
                .alternative_costs
                .iter()
                .map(|cost| (card.name.clone(), cost.clone()))
        })
        .collect()
}

#[test]
fn allosaurus_riders_cost_reads_as_its_rules_text() {
    let rider = card_by_name(RIDER).unwrap();

    let texts: Vec<String> = rider
        .casting
        .alternative_costs
        .iter()
        .map(AlternativeCost::text)
        .collect();

    assert_eq!(texts, ["Exile two green cards from your hand"]);
}

#[test]
fn one_exiled_card_reads_with_an_article() {
    let cost = AlternativeCost::pitch(vec![Color::Blue]);

    assert_eq!(cost.text(), "Exile a blue card from your hand");
}

#[test]
fn identical_parts_read_as_one_clause_with_their_count() {
    let cost = AlternativeCost::pitch_any_turn(vec![Color::Green], TWO_GREEN_CARDS);

    assert_eq!(clauses(&cost.text()).len(), 1);
}

#[test]
fn no_alternative_cost_in_the_registry_names_an_engine_word() {
    let costs = every_alternative_cost();
    assert!(!costs.is_empty());

    for (card, cost) in costs {
        let text = cost.text();
        assert!(!text.is_empty(), "{card} has an empty cost text");
        for kind in INTERNAL_KINDS {
            assert!(
                !text.contains(kind.label()),
                "{card}: {text:?} names {}",
                kind.label()
            );
        }
        assert!(
            !text.contains(DEBUG_MARKS),
            "{card}: {text:?} looks like debug output"
        );
        assert!(
            !text.split_whitespace().any(is_camel_case),
            "{card}: {text:?} has a word in the engine's case"
        );
    }
}

#[test]
fn no_alternative_cost_in_the_registry_repeats_a_clause() {
    for (card, cost) in every_alternative_cost() {
        let text = cost.text();
        let parts = clauses(&text);
        let distinct: BTreeSet<&String> = parts.iter().collect();
        assert_eq!(
            distinct.len(),
            parts.len(),
            "{card}: {text:?} repeats a clause"
        );
    }
}
