use std::collections::{BTreeMap, BTreeSet};

use crate::game::effect::extended::{ExtendedCondition, ExtendedEffect, ExtendedTargetKind};
use crate::game::effect::{
    Condition, ControllerFilter, Effect, PlayerSpec, TargetKind, TargetSpec, TokenSource, Value,
};
use crate::game::mana::ManaType;
use crate::game::text::{capitalized, number_word, uncapitalized, with_article};

use super::nouns::{
    is_player_target, selector_noun, target_noun, up_to_one_target_noun, your_permanent_noun,
    Quantity,
};
use super::objects::{library_card_noun, placement, token_noun};
use super::{extended_part, merged_continuous, named_part};

/// Only an ability with no effect reaches this text.
const NO_EFFECT: &str = "This ability does nothing";
const THIS_PERMANENT: &str = "this permanent";
const IT: &str = "it";
const THAT_PLAYER: &str = "that player";
const TARGET_PLAYER: &str = "target player";
const EACH_OPPONENT: &str = "each opponent";
const EACH_PLAYER: &str = "each player";
const YOU: &str = "you";
const YOUR: &str = "your";
const ENERGY_SYMBOL: &str = "{E}";
const CLAUSE_SEPARATOR: &str = ", then ";
const SENTENCE_SEPARATOR: &str = ". ";
const SENTENCE_END: char = '.';
const MOST_SYMBOLS: u32 = 5;

const MANA_SYMBOLS: [(ManaType, &str); 6] = [
    (ManaType::White, "{W}"),
    (ManaType::Blue, "{U}"),
    (ManaType::Black, "{B}"),
    (ManaType::Red, "{R}"),
    (ManaType::Green, "{G}"),
    (ManaType::Colorless, "{C}"),
];

/// A verb for "you" and for another player. A card prints some verbs with
/// no "you": "Draw a card", but "You gain 3 life".
pub(super) struct Verb {
    you: &'static str,
    other: &'static str,
    names_you: bool,
}

const DRAW: Verb = Verb::imperative("draw", "draws");
const DISCARD: Verb = Verb::imperative("discard", "discards");
const MILL: Verb = Verb::imperative("mill", "mills");
const SCRY: Verb = Verb::imperative("scry", "scries");
const SURVEIL: Verb = Verb::imperative("surveil", "surveils");
const CREATE: Verb = Verb::imperative("create", "creates");
const ADD: Verb = Verb::imperative("add", "adds");
const AMASS: Verb = Verb::imperative("amass", "amasses");
const GAIN: Verb = Verb::with_you("gain", "gains");
const LOSE: Verb = Verb::with_you("lose", "loses");
const GET: Verb = Verb::with_you("get", "gets");
pub(super) const HAVE: Verb = Verb::with_you("have", "has");

impl Verb {
    const fn imperative(you: &'static str, other: &'static str) -> Self {
        Self {
            you,
            other,
            names_you: false,
        }
    }

    const fn with_you(you: &'static str, other: &'static str) -> Self {
        Self {
            you,
            other,
            names_you: true,
        }
    }
}

/// One effect in words. A clause follows the clause before it after ",
/// then". A sentence that a card definition carries stands alone.
pub(super) struct Part {
    pub(super) text: String,
    stands_alone: bool,
}

impl Part {
    pub(super) fn clause(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            stands_alone: false,
        }
    }

    pub(super) fn sentence(text: &str) -> Self {
        Self {
            text: text.trim_end_matches(SENTENCE_END).to_string(),
            stands_alone: true,
        }
    }

    pub(super) fn silent() -> Self {
        Self::clause(String::new())
    }
}

/// Writes the effects of one ability. It remembers the targets it has
/// named, so the next effect on the same target says "it".
#[derive(Default)]
pub(super) struct Writer {
    named_targets: BTreeSet<usize>,
    declared_kinds: BTreeMap<usize, Vec<TargetKind>>,
    target_optional: bool,
}

impl Writer {
    /// Marks the first target the effect names as "up to one target".
    pub(super) fn with_optional_target(mut self, optional: bool) -> Self {
        self.target_optional = optional;
        self
    }

    /// `None` when the effect, or an effect inside it, has no words here.
    pub(super) fn part(&mut self, effect: &Effect) -> Option<Part> {
        let text = match effect {
            Effect::DealDamage { amount, target } => format!(
                "Deal {} to {}",
                Quantity::of(amount)?.amount_of("damage"),
                self.target(target)
            ),
            Effect::GainLife { amount, player } => {
                self.does(player, &GAIN, &Quantity::of(amount)?.amount_of("life"))
            }
            Effect::LoseLife { amount, player } => {
                self.does(player, &LOSE, &Quantity::of(amount)?.amount_of("life"))
            }
            Effect::DrawCards { count, player } => self.does(player, &DRAW, &cards(count)?),
            Effect::Discard { count, player } => self.does(player, &DISCARD, &cards(count)?),
            Effect::Mill { count, player } => self.does(player, &MILL, &cards(count)?),
            Effect::AddMana {
                mana_type,
                amount,
                player,
            } => {
                let symbol = MANA_SYMBOLS
                    .iter()
                    .find(|(entry, _)| entry == mana_type)
                    .map(|(_, symbol)| *symbol)?;
                self.does(player, &ADD, &symbols(amount, symbol)?)
            }
            Effect::GainEnergy { amount, player } => {
                self.does(player, &GET, &symbols(amount, ENERGY_SYMBOL)?)
            }
            Effect::Destroy { target } => format!("Destroy {}", self.target(target)),
            Effect::Exile { target } => format!("Exile {}", self.target(target)),
            Effect::Bounce { target } => self.bounce(target),
            Effect::Tap { target } => format!("Tap {}", self.target(target)),
            Effect::Untap { target } => format!("Untap {}", self.target(target)),
            Effect::Counter { target } => format!("Counter {}", self.target(target)),
            Effect::AddCounters {
                target,
                counter,
                count,
            } => format!(
                "Put {} on {}",
                counters(count, &counter.label())?,
                self.target(target)
            ),
            Effect::RemoveCounters {
                target,
                counter,
                count,
            } => format!(
                "Remove {} from {}",
                counters(count, &counter.label())?,
                self.target(target)
            ),
            Effect::ModifyPowerToughness {
                target,
                power,
                toughness,
            } => format!(
                "{} gets {power:+}/{toughness:+} until end of turn",
                capitalized(&self.target(target))
            ),
            Effect::Scry { count, player } => {
                self.does(player, &SCRY, &Quantity::of(count)?.number()?)
            }
            Effect::Surveil { count, player } => {
                self.does(player, &SURVEIL, &Quantity::of(count)?.number()?)
            }
            Effect::Amass {
                subtype,
                count,
                player,
            } => {
                let number = Quantity::of(count)?.number()?;
                self.does(player, &AMASS, &format!("{subtype}s {number}"))
            }
            Effect::CreateToken {
                token,
                count,
                player,
            } => {
                let tokens = self.tokens(token, count)?;
                self.does(player, &CREATE, &tokens)
            }
            Effect::CreateTokenAttacking {
                token,
                count,
                player,
            } => {
                let tokens = self.tokens(token, count)?;
                self.does(player, &CREATE, &format!("{tokens} tapped and attacking"))
            }
            Effect::SearchLibrary {
                filter,
                destination,
                count,
                reveal,
                tapped,
                shuffle,
            } => {
                let plural = *count > 1;
                let found = if plural {
                    format!(
                        "up to {} {}",
                        number_word(*count),
                        library_card_noun(filter, true)
                    )
                } else {
                    with_article(&library_card_noun(filter, false))
                };
                let put = placement(*destination, *reveal, *tapped, plural)?;
                let shuffled = if *shuffle { ", then shuffle" } else { "" };
                format!("Search your library for {found}, {put}{shuffled}")
            }
            Effect::Imprint { filter } => format!(
                "You may exile {} from your hand",
                with_article(&library_card_noun(filter, false))
            ),
            Effect::Described { text } => return Some(Part::sentence(text)),
            Effect::Sequence(effects) => return self.sequence(effects),
            Effect::Conditional {
                condition,
                then_effect,
                else_effect: None,
            } => {
                let then = self.part(then_effect)?;
                format!("{} if {}", then.text, condition_text(condition)?)
            }
            Effect::Extended(extended) => return extended_part(self, extended),
            other => return named_part(other),
        };
        Some(Part::clause(text))
    }

    fn sequence(&mut self, effects: &[Effect]) -> Option<Part> {
        if let Some(merged) = merged_continuous(self, effects) {
            return Some(Part::clause(merged));
        }
        let parts: Vec<Part> = effects
            .iter()
            .map(|effect| self.part(effect))
            .collect::<Option<Vec<_>>>()?
            .into_iter()
            .filter(|part| !part.text.is_empty())
            .collect();
        let mut parts = parts.into_iter();
        let Some(first) = parts.next() else {
            return Some(Part::clause(NO_EFFECT));
        };
        let mut text = first.text;
        for part in parts {
            if part.stands_alone {
                text.push_str(SENTENCE_SEPARATOR);
                text.push_str(&part.text);
            } else {
                text.push_str(CLAUSE_SEPARATOR);
                text.push_str(&uncapitalized(&part.text));
            }
        }
        Some(Part::clause(text))
    }

    /// CR 115.1: says what the target with this index is, for the effects
    /// that name it as a player.
    pub(super) fn declare(&mut self, index: usize, kinds: &[TargetKind]) {
        self.declared_kinds.insert(index, kinds.to_vec());
    }

    /// "target creature" the first time, and "it" after that.
    pub(super) fn target(&mut self, target: &TargetSpec) -> String {
        match target {
            TargetSpec::Chosen { index, valid_kinds } => {
                if self.named_targets.insert(*index) {
                    if self.target_optional {
                        up_to_one_target_noun(valid_kinds)
                    } else {
                        target_noun(valid_kinds)
                    }
                } else if is_player_target(valid_kinds) {
                    THAT_PLAYER.to_string()
                } else {
                    IT.to_string()
                }
            }
            TargetSpec::Each(selector) => format!("each {}", selector_noun(selector, false)),
            TargetSpec::Source => THIS_PERMANENT.to_string(),
        }
    }

    /// "target player" the first time, and "that player" after that.
    /// `None` for the controller.
    fn other_player(&mut self, player: &PlayerSpec) -> Option<String> {
        Some(match player {
            PlayerSpec::Controller => return None,
            PlayerSpec::Opponent => EACH_OPPONENT.to_string(),
            PlayerSpec::Each => EACH_PLAYER.to_string(),
            PlayerSpec::TargetPlayer(index) => {
                if !self.named_targets.insert(*index) {
                    THAT_PLAYER.to_string()
                } else if let Some(kinds) = self.declared_kinds.get(index) {
                    target_noun(kinds)
                } else {
                    TARGET_PLAYER.to_string()
                }
            }
        })
    }

    /// "you", "each opponent" or "target player", as the object of a verb.
    pub(super) fn player_object(&mut self, player: &PlayerSpec) -> String {
        self.other_player(player).unwrap_or_else(|| YOU.to_string())
    }

    /// "Draw a card", "You gain 3 life" or "Target player draws a card".
    pub(super) fn does(&mut self, player: &PlayerSpec, verb: &Verb, rest: &str) -> String {
        match self.other_player(player) {
            Some(other) => format!("{} {} {rest}", capitalized(&other), verb.other),
            None if verb.names_you => format!("You {} {rest}", verb.you),
            None => format!("{} {rest}", capitalized(verb.you)),
        }
    }

    pub(super) fn whose(&mut self, player: &PlayerSpec) -> String {
        self.other_player(player)
            .map_or_else(|| YOUR.to_string(), |other| format!("{other}'s"))
    }

    /// CR 400.3: a card that leaves a graveyard goes to its owner's hand,
    /// so a card in your graveyard goes to your hand.
    fn bounce(&mut self, target: &TargetSpec) -> String {
        let from_your_graveyard = matches!(
            target,
            TargetSpec::Chosen { valid_kinds, .. } if valid_kinds.iter().all(is_your_graveyard_card)
        );
        let hand = if from_your_graveyard {
            "your hand"
        } else {
            "its owner's hand"
        };
        format!("Return {} to {hand}", self.target(target))
    }

    fn tokens(&mut self, token: &TokenSource, count: &Value) -> Option<String> {
        let quantity = Quantity::of(count)?;
        Some(match token {
            TokenSource::Defined(definition) => quantity.of_things(
                &token_noun(definition, false),
                &token_noun(definition, true),
            ),
            TokenSource::Named(name) => {
                quantity.of_things(&format!("{name} token"), &format!("{name} tokens"))
            }
            TokenSource::CopyOf(target) => {
                let copied = self.target(target);
                quantity.of_things(
                    &format!("token that's a copy of {copied}"),
                    &format!("tokens that are copies of {copied}"),
                )
            }
        })
    }
}

fn is_your_graveyard_card(kind: &TargetKind) -> bool {
    matches!(
        kind,
        TargetKind::Extended(ExtendedTargetKind::Restricted {
            kind,
            controller: ControllerFilter::You,
            ..
        }) if **kind == TargetKind::Extended(ExtendedTargetKind::CardInGraveyard)
    )
}

fn cards(count: &Value) -> Option<String> {
    Some(Quantity::of(count)?.of_things("card", "cards"))
}

fn counters(count: &Value, label: &str) -> Option<String> {
    Some(Quantity::of(count)?.of_things(&format!("{label} counter"), &format!("{label} counters")))
}

/// "{C}{C}{C}" for a few symbols, and "7 {C}" for more.
fn symbols(amount: &Value, symbol: &str) -> Option<String> {
    Some(match Quantity::of(amount)? {
        Quantity::Number(number) if number <= MOST_SYMBOLS => {
            symbol.repeat(usize::try_from(number).ok()?)
        }
        other => other.amount_of(symbol),
    })
}

fn condition_text(condition: &Condition) -> Option<String> {
    match condition {
        Condition::ControlPermanent(selector) => Some(format!(
            "you control {}",
            with_article(&your_permanent_noun(selector)?)
        )),
        Condition::Extended(ExtendedCondition::ControlPermanentOtherThanSource { selector }) => {
            Some(format!(
                "you control another {}",
                your_permanent_noun(selector)?
            ))
        }
        _ => None,
    }
}

pub(super) fn continuous_effects(effects: &[Effect]) -> Option<Vec<&ExtendedEffect>> {
    effects
        .iter()
        .map(|effect| match effect {
            Effect::Extended(extended)
                if matches!(extended.as_ref(), ExtendedEffect::Continuous { .. }) =>
            {
                Some(extended.as_ref())
            }
            _ => None,
        })
        .collect()
}
