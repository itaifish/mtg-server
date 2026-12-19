use super::CounterType;
use crate::game::ability::{
    CARD_NAME_COUNTER_PREFIX, CHOSEN_COLOR_COUNTER_PREFIX, CHOSEN_CREATURE_TYPE_COUNTER_PREFIX,
    EXILED_WITH_COUNTER_PREFIX, IMPRINT_COUNTER_PREFIX,
};
use crate::game::continuous::CHOSEN_NUMBER_COUNTER_PREFIX;
use crate::game::mana::Color;

const LINKED_CARD_LABEL: &str = "exiled card";
const COLORS: [Color; 5] = [
    Color::White,
    Color::Blue,
    Color::Black,
    Color::Red,
    Color::Green,
];

/// CR 122.1
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterKind {
    /// CR 122.1a
    PowerToughness,
    /// CR 122.1b
    Keyword,
    /// CR 122.1c
    Shield,
    /// CR 122.1d
    Stun,
    /// CR 122.1e
    Loyalty,
    /// CR 122.1g
    Defense,
    /// CR 122.1h
    Finality,
    Named,
    /// CR 105.4: the color chosen as the permanent entered.
    ChosenColor,
    /// CR 205.3m: the creature type chosen as the permanent entered.
    ChosenCreatureType,
    ChosenName,
    ChosenNumber,
    LinkedCard,
}

const RECORD_PREFIXES: [(&str, CounterKind); 6] = [
    (CHOSEN_COLOR_COUNTER_PREFIX, CounterKind::ChosenColor),
    (
        CHOSEN_CREATURE_TYPE_COUNTER_PREFIX,
        CounterKind::ChosenCreatureType,
    ),
    (CARD_NAME_COUNTER_PREFIX, CounterKind::ChosenName),
    (CHOSEN_NUMBER_COUNTER_PREFIX, CounterKind::ChosenNumber),
    (IMPRINT_COUNTER_PREFIX, CounterKind::LinkedCard),
    (EXILED_WITH_COUNTER_PREFIX, CounterKind::LinkedCard),
];

impl CounterType {
    pub fn kind(&self) -> CounterKind {
        match self {
            Self::PowerToughness(_) => CounterKind::PowerToughness,
            Self::Shield => CounterKind::Shield,
            Self::Stun => CounterKind::Stun,
            Self::Loyalty => CounterKind::Loyalty,
            Self::Defense => CounterKind::Defense,
            Self::Finality => CounterKind::Finality,
            Self::Named(name) => record(name).map_or(CounterKind::Named, |(kind, _)| kind),
            _ => CounterKind::Keyword,
        }
    }

    pub fn display_label(&self) -> String {
        match self {
            Self::Named(name) => match record(name) {
                Some((CounterKind::LinkedCard, _)) => LINKED_CARD_LABEL.into(),
                Some((_, value)) => value,
                None => name.clone(),
            },
            other => other.label(),
        }
    }

    /// CR 105.4: the color a chosen-color counter records.
    pub fn chosen_color(&self) -> Option<Color> {
        let Self::Named(name) = self else {
            return None;
        };
        let value = name.strip_prefix(CHOSEN_COLOR_COUNTER_PREFIX)?;
        COLORS
            .into_iter()
            .find(|color| format!("{color:?}") == value)
    }

    /// CR 205.3m: the creature type a chosen-creature-type counter records.
    pub fn chosen_creature_type(&self) -> Option<&str> {
        let Self::Named(name) = self else {
            return None;
        };
        name.strip_prefix(CHOSEN_CREATURE_TYPE_COUNTER_PREFIX)
    }

    pub fn is_record(&self) -> bool {
        !matches!(
            self.kind(),
            CounterKind::PowerToughness
                | CounterKind::Keyword
                | CounterKind::Shield
                | CounterKind::Stun
                | CounterKind::Loyalty
                | CounterKind::Defense
                | CounterKind::Finality
                | CounterKind::Named
        )
    }
}

fn record(name: &str) -> Option<(CounterKind, String)> {
    RECORD_PREFIXES.iter().find_map(|(prefix, kind)| {
        name.strip_prefix(prefix)
            .map(|value| (*kind, value.to_string()))
    })
}
