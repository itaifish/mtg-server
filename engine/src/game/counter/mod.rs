use serde::{Deserialize, Serialize};

/// CR 208: a change to power and toughness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PtModifier {
    pub power: i32,
    pub toughness: i32,
}

/// CR 122.1: a counter is a marker placed on an object or player that modifies
/// its characteristics or interacts with a rule, ability, or effect. Counters
/// are not objects and have no characteristics.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CounterType {
    /// CR 122.1a
    PowerToughness(PtModifier),

    // CR 122.1b: the keyword counters, from Flying to Vigilance.
    Flying,
    FirstStrike,
    DoubleStrike,
    Deathtouch,
    Decayed,
    Exalted,
    Haste,
    Hexproof,
    Indestructible,
    Lifelink,
    Menace,
    Reach,
    Shadow,
    Trample,
    Vigilance,

    /// CR 122.1c
    Shield,
    /// CR 122.1d
    Stun,
    /// CR 122.1e
    Loyalty,
    /// CR 122.1g, 310.4
    Defense,
    /// CR 122.1h
    Finality,

    /// Any other counter, such as charge, lore or time.
    Named(String),
}

const PLUS_ONE_PLUS_ONE: PtModifier = PtModifier {
    power: 1,
    toughness: 1,
};
const MINUS_ONE_MINUS_ONE: PtModifier = PtModifier {
    power: -1,
    toughness: -1,
};

impl CounterType {
    pub fn plus_one_plus_one() -> Self {
        CounterType::PowerToughness(PLUS_ONE_PLUS_ONE)
    }

    pub fn minus_one_minus_one() -> Self {
        CounterType::PowerToughness(MINUS_ONE_MINUS_ONE)
    }

    /// CR 122.1a
    pub fn pt_modifier(&self) -> Option<PtModifier> {
        match self {
            CounterType::PowerToughness(m) => Some(*m),
            _ => None,
        }
    }

    /// CR 122.1b
    pub fn grants_keyword(&self) -> bool {
        matches!(
            self,
            CounterType::Flying
                | CounterType::FirstStrike
                | CounterType::DoubleStrike
                | CounterType::Deathtouch
                | CounterType::Decayed
                | CounterType::Exalted
                | CounterType::Haste
                | CounterType::Hexproof
                | CounterType::Indestructible
                | CounterType::Lifelink
                | CounterType::Menace
                | CounterType::Reach
                | CounterType::Shadow
                | CounterType::Trample
                | CounterType::Vigilance
        )
    }

    /// CR 122.3: +1/+1 and -1/-1 counters on the same permanent remove each
    /// other as a state-based action.
    pub fn annihilates_with(&self, other: &CounterType) -> bool {
        matches!(
            (self, other),
            (CounterType::PowerToughness(a), CounterType::PowerToughness(b))
                if (*a == PLUS_ONE_PLUS_ONE && *b == MINUS_ONE_MINUS_ONE)
                    || (*a == MINUS_ONE_MINUS_ONE && *b == PLUS_ONE_PLUS_ONE)
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CounterEntry {
    pub counter_type: CounterType,
    pub count: u32,
}

mod kind;
mod label;

pub use kind::CounterKind;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_kind;
#[cfg(test)]
mod tests_label;
