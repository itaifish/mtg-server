use crate::game::card::CardType;
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind, ExtendedValue};
use crate::game::effect::{ControllerFilter, Filter, Selector, TargetKind, Value, ANY_TARGET};
use crate::game::mana::Color;
use crate::game::text::{lower_words, number_word, or_list, with_article};

const ANY_TARGET_TEXT: &str = "any target";
const PLAYER: &str = "player";
const PERMANENT: &str = "permanent";
const CREATURE: &str = "creature";
const CARD: &str = "card";
const X: &str = "X";
const OTHER: &str = "other ";

const KIND_NOUNS: [(TargetKind, &str); 9] = [
    (TargetKind::Player, PLAYER),
    (TargetKind::Creature, CREATURE),
    (TargetKind::Planeswalker, "planeswalker"),
    (TargetKind::Battle, "battle"),
    (TargetKind::Artifact, "artifact"),
    (TargetKind::Enchantment, "enchantment"),
    (TargetKind::Land, "land"),
    (TargetKind::Permanent, PERMANENT),
    (TargetKind::Spell, "spell"),
];

const CONTROLLER_OF_ONE: [(ControllerFilter, &str); 3] = [
    (ControllerFilter::You, " you control"),
    (ControllerFilter::Opponent, " an opponent controls"),
    (ControllerFilter::Any, ""),
];

const THAT_PLAYER_CONTROLS: &str = " that player controls";

const CONTROLLER_OF_EACH: [(ControllerFilter, &str); 3] = [
    (ControllerFilter::You, " you control"),
    (ControllerFilter::Opponent, " your opponents control"),
    (ControllerFilter::Any, ""),
];

const GRAVEYARD_OF: [(ControllerFilter, &str); 3] = [
    (ControllerFilter::You, " from your graveyard"),
    (ControllerFilter::Opponent, " from an opponent's graveyard"),
    (ControllerFilter::Any, " from a graveyard"),
];

const COUNTED_VALUES: [(ExtendedValue, &str); 7] = [
    (
        ExtendedValue::PowerOfTappedCostCreature,
        "the power of the creature tapped for the cost",
    ),
    (
        ExtendedValue::OpponentsWhoLostLifeThisTurn,
        "the number of opponents who lost life this turn",
    ),
    (
        ExtendedValue::LibrarySizeHalfRoundedUp,
        "half the number of cards in your library, rounded up",
    ),
    (
        ExtendedValue::CardsInHand,
        "the number of cards in your hand",
    ),
    (
        ExtendedValue::ColorsOfManaSpent,
        "the number of colors of mana spent to cast this",
    ),
    (
        ExtendedValue::CardTypesInGraveyard,
        "the number of card types among cards in your graveyard",
    ),
    (
        ExtendedValue::InstantsAndSorceriesCastThisTurn,
        "the number of instant and sorcery spells you cast this turn",
    ),
];

fn lookup<K: PartialEq, const N: usize>(
    table: &[(K, &'static str); N],
    key: &K,
) -> Option<&'static str> {
    table
        .iter()
        .find(|(entry, _)| entry == key)
        .map(|(_, text)| *text)
}

pub(super) enum Quantity {
    Number(u32),
    X,
    /// "the number of creatures you control"
    Counted(String),
}

impl Quantity {
    pub(super) fn of(value: &Value) -> Option<Self> {
        Some(match value {
            Value::Constant(number) => Self::Number(*number),
            Value::X => Self::X,
            Value::Count(selector) => {
                Self::Counted(format!("the number of {}", selector_noun(selector, true)))
            }
            Value::Extended(ExtendedValue::CountersOnSource(counter)) => Self::Counted(format!(
                "the number of {} counters on this permanent",
                counter.label()
            )),
            Value::Extended(extended) => {
                Self::Counted(lookup(&COUNTED_VALUES, extended)?.to_string())
            }
        })
    }

    /// "3 damage", "X damage" or "damage equal to the number of creatures
    /// you control".
    pub(super) fn amount_of(&self, noun: &str) -> String {
        match self {
            Self::Number(number) => format!("{number} {noun}"),
            Self::X => format!("{X} {noun}"),
            Self::Counted(counted) => format!("{noun} equal to {counted}"),
        }
    }

    /// "a card", "two cards", "X cards" or "cards equal to the number of
    /// cards in your hand".
    pub(super) fn of_things(&self, singular: &str, plural: &str) -> String {
        match self {
            Self::Number(1) => with_article(singular),
            Self::Number(number) => format!("{} {plural}", number_word(*number)),
            Self::X => format!("{X} {plural}"),
            Self::Counted(counted) => format!("{plural} equal to {counted}"),
        }
    }

    /// "2" or "X", for a keyword action such as scry. `None` for a
    /// counted value, which no keyword action here takes.
    pub(super) fn number(&self) -> Option<String> {
        match self {
            Self::Number(number) => Some(number.to_string()),
            Self::X => Some(X.to_string()),
            Self::Counted(_) => None,
        }
    }
}

pub(super) fn color_name(color: Color) -> String {
    lower_words(&format!("{color:?}"))
}

pub(super) fn card_type_name(card_type: CardType) -> String {
    lower_words(&format!("{card_type:?}"))
}

/// The word a filter puts in front of the noun, such as "red" or "Cat".
/// `None` for a filter that is not one word.
fn adjective(filter: &Filter) -> Option<String> {
    match filter {
        Filter::HasColor(color) => Some(color_name(*color)),
        Filter::HasType(card_type) => Some(card_type.to_lowercase()),
        Filter::HasSubtype(subtype) => Some(subtype.clone()),
        Filter::Extended(ExtendedFilter::Not(inner)) => negated_adjective(inner),
        Filter::Extended(ExtendedFilter::CardType(card_type)) => Some(card_type_name(*card_type)),
        Filter::Extended(ExtendedFilter::Supertype(supertype)) => {
            Some(lower_words(&format!("{supertype:?}")))
        }
        Filter::Extended(ExtendedFilter::Token) => Some("token".into()),
        Filter::Extended(ExtendedFilter::AnyOf(filters)) => {
            let words: Vec<String> = filters.iter().filter_map(adjective).collect();
            (words.len() == filters.len()).then(|| or_list(&words))
        }
        _ => None,
    }
}

/// "noncreature" or "nontoken" for a filter that excludes one kind.
fn negated_adjective(filter: &Filter) -> Option<String> {
    match filter {
        Filter::HasColor(color) => Some(format!("non{}", color_name(*color))),
        Filter::HasType(card_type) => Some(format!("non{}", card_type.to_lowercase())),
        Filter::HasSubtype(subtype) => Some(format!("non-{subtype}")),
        Filter::Extended(ExtendedFilter::CardType(card_type)) => {
            Some(format!("non{}", card_type_name(*card_type)))
        }
        Filter::Extended(ExtendedFilter::Supertype(supertype)) => {
            Some(format!("non{}", lower_words(&format!("{supertype:?}"))))
        }
        Filter::Extended(ExtendedFilter::Token) => Some("nontoken".into()),
        Filter::Extended(ExtendedFilter::Colored) => Some("colorless".into()),
        _ => None,
    }
}

/// "red Cat " for the filters that are one word each. A filter with no
/// word is left out, so the noun names more objects than the effect
/// takes.
fn adjectives(filters: &[Filter]) -> String {
    filters
        .iter()
        .filter_map(adjective)
        .map(|word| format!("{word} "))
        .collect()
}

fn is_other_than_source(filter: &Filter) -> bool {
    *filter == Filter::Extended(ExtendedFilter::OtherThanSource)
}

fn selector_parts(selector: &Selector) -> (&'static str, &ControllerFilter, &[Filter]) {
    match selector {
        Selector::Creatures {
            controller,
            filters,
        } => (CREATURE, controller, filters),
        Selector::Permanents {
            controller,
            filters,
        } => (PERMANENT, controller, filters),
        Selector::Players { filters } => (PLAYER, &ControllerFilter::Any, filters),
    }
}

/// "creatures you control" or "blue permanent you control". The noun is
/// plural when `plural` is set.
pub(super) fn selector_noun(selector: &Selector, plural: bool) -> String {
    let (noun, controller, filters) = selector_parts(selector);
    let other = if filters.iter().any(is_other_than_source) {
        OTHER
    } else {
        ""
    };
    let ending = if plural { "s" } else { "" };
    let controlled = lookup(&CONTROLLER_OF_EACH, controller).unwrap_or_default();
    format!("{other}{}{ending}{controlled}", described(noun, filters))
}

/// "blue permanent", or "Cat" for a permanent with that subtype: a card
/// prints "each Cat you control".
fn described(noun: &str, filters: &[Filter]) -> String {
    let subtype = filters.iter().find_map(|filter| match filter {
        Filter::HasSubtype(subtype) if noun == PERMANENT => Some(subtype),
        _ => None,
    });
    match subtype {
        Some(subtype) => {
            let rest: Vec<Filter> = filters
                .iter()
                .filter(|filter| **filter != Filter::HasSubtype(subtype.clone()))
                .cloned()
                .collect();
            format!("{}{subtype}", adjectives(&rest))
        }
        None => format!("{}{noun}", adjectives(filters)),
    }
}

/// "blue permanent" for a selector of permanents you control. `None` for
/// a selector of other permanents.
pub(super) fn your_permanent_noun(selector: &Selector) -> Option<String> {
    let (noun, controller, filters) = selector_parts(selector);
    (*controller == ControllerFilter::You && noun != PLAYER).then(|| described(noun, filters))
}

fn kind_noun(kind: &TargetKind) -> (String, &'static str) {
    match kind {
        TargetKind::Extended(ExtendedTargetKind::Opponent) => ("opponent".into(), ""),
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => {
            (CARD.into(), " in a graveyard")
        }
        TargetKind::Extended(ExtendedTargetKind::Restricted {
            kind,
            controller,
            filters,
        }) => {
            let in_graveyard = **kind == TargetKind::Extended(ExtendedTargetKind::CardInGraveyard);
            if in_graveyard {
                let place = lookup(&GRAVEYARD_OF, controller).unwrap_or_default();
                (format!("{}{CARD}", adjectives(filters)), place)
            } else {
                let (noun, _) = kind_noun(kind);
                let controlled = lookup(&CONTROLLER_OF_ONE, controller).unwrap_or_default();
                (format!("{}{noun}", adjectives(filters)), controlled)
            }
        }
        TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, .. }) => {
            let (noun, _) = kind_noun(kind);
            (noun, THAT_PLAYER_CONTROLS)
        }
        plain => (
            lookup(&KIND_NOUNS, plain).unwrap_or(PERMANENT).to_string(),
            "",
        ),
    }
}

/// CR 115.1: "any target", "target creature" or "target artifact or
/// creature an opponent controls".
pub(super) fn target_noun(kinds: &[TargetKind]) -> String {
    if kinds == ANY_TARGET {
        return ANY_TARGET_TEXT.to_string();
    }
    let nouns: Vec<(String, &str)> = kinds.iter().map(kind_noun).collect();
    let shared_ending = nouns
        .first()
        .map(|(_, ending)| *ending)
        .filter(|first| nouns.iter().all(|(_, ending)| ending == first));
    let text = match shared_ending {
        Some(ending) => {
            let names: Vec<String> = nouns.into_iter().map(|(noun, _)| noun).collect();
            format!("{}{ending}", or_list(&names))
        }
        None => {
            let names: Vec<String> = nouns
                .into_iter()
                .map(|(noun, ending)| format!("{noun}{ending}"))
                .collect();
            or_list(&names)
        }
    };
    format!("target {text}")
}

/// "up to one target creature" when the player may choose no target.
pub(super) fn up_to_one_target_noun(kinds: &[TargetKind]) -> String {
    if kinds == ANY_TARGET {
        return "up to one target".to_string();
    }
    format!("up to one {}", target_noun(kinds))
}

/// Whether every kind is a player, so the target is "that player" when an
/// effect names it again.
pub(super) fn is_player_target(kinds: &[TargetKind]) -> bool {
    !kinds.is_empty()
        && kinds.iter().all(|kind| {
            matches!(
                kind,
                TargetKind::Player | TargetKind::Extended(ExtendedTargetKind::Opponent)
            )
        })
}
