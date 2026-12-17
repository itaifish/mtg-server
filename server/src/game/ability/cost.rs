use serde::{Deserialize, Serialize};

use crate::game::counter::CounterType;
use crate::game::effect::extended::ExtendedFilter;
use crate::game::effect::Filter;
use crate::game::mana::{ManaCost, ManaSymbol, ManaType, SymbolPayment};
use crate::game::text::with_article;

const TAP_TEXT: &str = "{T}";
const SACRIFICE_SELF_TEXT: &str = "Sacrifice this permanent";
const EXILE_SELF_TEXT: &str = "Exile this card";
const EXERT_SELF_TEXT: &str = "Exert this permanent";
const DISCARD_SELF_TEXT: &str = "Discard this card";
const RETURN_ATTACKER_TEXT: &str = "Return an unblocked attacker you control to hand";
const TAP_ANOTHER_CREATURE_TEXT: &str = "Tap another creature you control";
const RETURN_LAND_TEXT: &str = "Return a land you control to its owner's hand";
const ENERGY_SYMBOL: &str = "{E}";
const COST_SEPARATOR: &str = ", ";
const ANY_PERMANENT: &str = "permanent";
const ANOTHER: &str = "another";
const NONTOKEN: &str = "nontoken";
const WORD_SEPARATOR: &str = " ";
const CARD: &str = "card";
const CARDS: &str = "cards";
const COUNTER: &str = "counter";
const COUNTERS: &str = "counters";
const NO_LOYALTY_CHANGE: i32 = 0;

/// CR 118: one cost of an activated ability. "This" is the object the
/// ability is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AbilityCost {
    /// CR 107.5: {T}
    TapSelf,
    Mana(ManaCost),
    /// CR 701.21a
    SacrificeSelf,
    /// CR 701.21a: sacrifice `count` permanents that pass every filter. The
    /// player chooses them as the cost is paid.
    Sacrifice {
        count: u32,
        filters: Vec<Filter>,
    },
    /// CR 113.6m: exile this object from the zone the ability functions in.
    ExileSelf,
    /// CR 406.1: exile `count` cards that pass every filter from your
    /// graveyard, chosen as the cost is paid.
    ExileFromGraveyard {
        count: u32,
        filters: Vec<Filter>,
    },
    /// CR 119.4
    PayLife(u32),
    /// CR 701.9a: the player chooses the cards as the cost is paid.
    Discard(u32),
    /// CR 406.1: exile this many cards from your hand, chosen as the cost
    /// is paid.
    ExileFromHand(u32),
    /// CR 107.14
    PayEnergy(u32),
    /// CR 122.1
    RemoveCounters {
        counter: CounterType,
        count: u32,
    },
    /// CR 606.4: put this many loyalty counters on this permanent, or remove
    /// that many if the number is negative.
    Loyalty(i32),
    /// CR 701.43a
    ExertSelf,
    /// Tap another creature you control, chosen as the cost is paid.
    TapAnotherCreature,
    /// Remove counters from among permanents you control.
    RemoveCountersAmong {
        counter: CounterType,
        count: u32,
    },
    /// CR 702.29a: discard this card from your hand, as cycling does.
    DiscardSelf,
    /// CR 702.49a: return an unblocked attacking creature you control to
    /// its owner's hand, chosen as the cost is paid.
    ReturnUnblockedAttacker,
    /// CR 602.2b
    ReturnLandToHand,
}

impl AbilityCost {
    /// The cost as it is printed, for example "Pay 1 life".
    pub fn text(&self) -> String {
        match self {
            Self::TapSelf => TAP_TEXT.into(),
            Self::Mana(cost) => cost.to_string(),
            Self::SacrificeSelf => SACRIFICE_SELF_TEXT.into(),
            Self::Sacrifice { count, filters } => sacrifice_text(*count, filters),
            Self::ExileSelf => EXILE_SELF_TEXT.into(),
            Self::ExileFromGraveyard { count, filters } => {
                exile_from_graveyard_text(*count, filters)
            }
            Self::PayLife(amount) => format!("Pay {amount} life"),
            Self::Discard(count) => format!("Discard {}", counted(*count, CARD, CARDS)),
            Self::ExileFromHand(count) => {
                format!("Exile {} from your hand", counted(*count, CARD, CARDS))
            }
            Self::PayEnergy(amount) => format!("Pay {}", ENERGY_SYMBOL.repeat(*amount as usize)),
            Self::RemoveCounters { counter, count } => {
                format!("Remove {} from this permanent", counters(*count, counter))
            }
            // CR 606.4: a loyalty cost of zero is printed "0".
            Self::Loyalty(NO_LOYALTY_CHANGE) => NO_LOYALTY_CHANGE.to_string(),
            Self::Loyalty(change) => format!("{change:+}"),
            Self::ExertSelf => EXERT_SELF_TEXT.into(),
            Self::TapAnotherCreature => TAP_ANOTHER_CREATURE_TEXT.into(),
            Self::RemoveCountersAmong { counter, count } => format!(
                "Remove {} from among permanents you control",
                counters(*count, counter)
            ),
            Self::DiscardSelf => DISCARD_SELF_TEXT.into(),
            Self::ReturnUnblockedAttacker => RETURN_ATTACKER_TEXT.into(),
            Self::ReturnLandToHand => RETURN_LAND_TEXT.into(),
        }
    }

    /// CR 601.2b: whether the player chooses objects to pay this cost.
    pub fn needs_choice(&self) -> bool {
        matches!(
            self,
            Self::Sacrifice { .. }
                | Self::ExileFromGraveyard { .. }
                | Self::Discard(_)
                | Self::ExileFromHand(_)
                | Self::TapAnotherCreature
                | Self::ReturnUnblockedAttacker
                | Self::ReturnLandToHand
        )
    }
}

/// Every cost in printed order, for example "{T}, Pay 1 life".
pub fn costs_text(costs: &[AbilityCost]) -> String {
    costs
        .iter()
        .map(AbilityCost::text)
        .collect::<Vec<_>>()
        .join(COST_SEPARATOR)
}

fn counted(count: u32, singular: &str, plural: &str) -> String {
    if count == 1 {
        with_article(singular)
    } else {
        format!("{count} {plural}")
    }
}

fn counters(count: u32, counter: &CounterType) -> String {
    let label = counter.label();
    counted(
        count,
        &format!("{label} {COUNTER}"),
        &format!("{label} {COUNTERS}"),
    )
}

/// The noun a single card type or subtype filter stands for, such as
/// "creature" or "Food".
fn type_noun(filter: &Filter) -> Option<String> {
    match filter {
        Filter::HasType(card_type) => Some(card_type.to_lowercase()),
        Filter::HasSubtype(subtype) => Some(subtype.clone()),
        Filter::Extended(ExtendedFilter::CardType(card_type)) => {
            Some(format!("{card_type:?}").to_lowercase())
        }
        _ => None,
    }
}

/// "Sacrifice a creature" or "Sacrifice 2 permanents". Filters with no plain
/// noun fall back to listing the filters.
fn sacrifice_text(count: u32, filters: &[Filter]) -> String {
    let noun = match filters {
        [] => Some(ANY_PERMANENT.to_string()),
        [only] => type_noun(only),
        [only, other] if *other == Filter::Extended(ExtendedFilter::OtherThanSource) => {
            type_noun(only).filter(|_| count == 1)
        }
        _ => described_noun(filters),
    };
    let another = filters.contains(&Filter::Extended(ExtendedFilter::OtherThanSource));
    match noun {
        Some(noun) if another => format!("Sacrifice {ANOTHER} {noun}"),
        Some(noun) if count == 1 => format!("Sacrifice {}", with_article(&noun)),
        Some(noun) => format!("Sacrifice {count} {noun}s"),
        None => format!("Sacrifice {count} permanent(s): {}", filters_text(filters)),
    }
}

fn described_noun(filters: &[Filter]) -> Option<String> {
    let nouns: Vec<String> = filters.iter().filter_map(type_noun).collect();
    let [noun] = nouns.as_slice() else {
        return None;
    };
    let adjectives = filters
        .iter()
        .filter(|filter| type_noun(filter).is_none())
        .map(adjective)
        .collect::<Option<Vec<String>>>()?;
    Some(
        adjectives
            .into_iter()
            .chain([noun.clone()])
            .collect::<Vec<_>>()
            .join(WORD_SEPARATOR),
    )
}

fn adjective(filter: &Filter) -> Option<String> {
    match filter {
        Filter::HasColor(color) => Some(format!("{color:?}").to_lowercase()),
        Filter::Extended(ExtendedFilter::Not(inner))
            if **inner == Filter::Extended(ExtendedFilter::Token) =>
        {
            Some(NONTOKEN.into())
        }
        _ => None,
    }
}

/// "Exile 3 artifact cards from your graveyard".
fn exile_from_graveyard_text(count: u32, filters: &[Filter]) -> String {
    let noun = match filters {
        [only] => type_noun(only).map(|noun| format!("{noun} ")),
        _ => None,
    }
    .unwrap_or_default();
    let cards = if count == 1 { CARD } else { CARDS };
    format!("Exile {count} {noun}{cards} from your graveyard")
}

fn filters_text(filters: &[Filter]) -> String {
    filters
        .iter()
        .map(|filter| format!("{filter:?}"))
        .collect::<Vec<_>>()
        .join(COST_SEPARATOR)
}

/// The one payment that pays `cost`, when every symbol names its mana type.
/// `None` for a cost with a symbol that more than one type can pay.
pub fn only_payment(cost: &ManaCost) -> Option<Vec<SymbolPayment>> {
    cost.symbols
        .iter()
        .map(|symbol| {
            let mana_type = match symbol {
                ManaSymbol::Colored(color) => ManaType::from(*color),
                ManaSymbol::Colorless => ManaType::Colorless,
                _ => return None,
            };
            Some(SymbolPayment {
                paid_with: vec![mana_type],
            })
        })
        .collect()
}
