use crate::game::ability::AbilityEffect;
use crate::game::card::CardType;
use crate::game::continuous::{Duration, Modification};
use crate::game::effect::blink::BlinkEffect;
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ObjectAction};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::supplemental::SupplementalEffect;
use crate::game::effect::toolbox::ToolboxEffect;
use crate::game::effect::{Effect, PlayerSpec, TargetSpec};
use crate::game::keyword::Keyword;
use crate::game::text::{
    and_list, capitalized, lower_words, number_word, uncapitalized, with_article,
};

mod nouns;
mod objects;
mod sentence;

use nouns::{card_type_name, color_name, Quantity};
use objects::token_noun;
use sentence::{continuous_effects, Part, Writer, HAVE};

const TIME_COUNTER: &str = "time counter";
const TIME_COUNTERS: &str = "time counters";
const DAMAGE: &str = "damage";

/// What an effect does, for the effects whose sentence is always the
/// same.
const EFFECT_LABELS: [(&str, &str); 32] = [
    (
        "DestroyNonlandWithManaValueOfSourceCounters",
        "Destroy each nonland permanent with mana value equal to the number of counters on this",
    ),
    (
        "PlayerExilesGraveyardCard",
        "Target player exiles a card from their graveyard",
    ),
    (
        "LilianaPiles",
        "Separate target player's permanents into two piles, and that player sacrifices one pile",
    ),
    (
        "EachOpponentLoseLifeUnlessDiscard",
        "Each opponent loses life unless they discard a card",
    ),
    (
        "SacrificeLandsThenSearch",
        "Sacrifice any number of lands, then search your library for that many land cards",
    ),
    (
        "PutLandFromHand",
        "Put a land card from your hand onto the battlefield",
    ),
    (
        "SearchLibraryForFreeCast",
        "Exile cards from your library and cast them this turn without paying their mana costs",
    ),
    (
        "WishForArtifact",
        "Put an artifact card from outside the game or from exile into your hand",
    ),
    (
        "AnimateArtifact",
        "Target noncreature artifact becomes an artifact creature",
    ),
    ("CopyTargetSpell", "Copy target spell"),
    ("ReturnSourceToHand", "Return this card to your hand"),
    ("PlotSource", "Plot this card"),
    (
        "MayCastFromGraveyard",
        "You may cast target card from your graveyard this turn",
    ),
    ("GainClassLevel", "Gain the next level"),
    ("CreateEmblem", "Get an emblem"),
    (
        "ReturnImprinted",
        "Return the exiled card to its owner's hand",
    ),
    (
        "CastCopyOfImprinted",
        "Cast a copy of the exiled card without paying its mana cost",
    ),
    (
        "MayCastSorceriesAsFlash",
        "Cast sorcery spells as though they had flash until your next turn",
    ),
    (
        "ReturnSourceFromGraveyard",
        "Return this card from your graveyard to the battlefield",
    ),
    (
        "LoseLifePerCreatureCardInGraveyard",
        "Each opponent loses life equal to the number of creature cards in your graveyard",
    ),
    (
        "CopySourceMayCast",
        "Create a copy of this card. You may cast the copy",
    ),
    ("RingTemptsYou", "The Ring tempts you"),
    ("Proliferate", "Proliferate"),
    (
        "Ninjutsu",
        "Put this card onto the battlefield tapped and attacking",
    ),
    (
        "EachOpponentChoosesAndSacrificesRest",
        "Each opponent chooses an artifact, a creature, an enchantment and a planeswalker from among the nonland permanents they control, then sacrifices the rest",
    ),
    (
        "RevealUntilLandDealDamage",
        "Reveal cards from the top of your library until you reveal a land card. Deal damage equal to the number of nonland cards revealed to any target, or double that damage if the land is a Mountain. Put the revealed cards on the bottom of your library in any order",
    ),
    (
        "OpponentsCantGainLife",
        "Your opponents can't gain life this turn",
    ),
    (
        "DeflectNextDamage",
        "The next time a source of your choice would deal damage to you this turn, prevent that damage and deal that much damage to that source's controller",
    ),
    (
        "DefenderRevealsTop",
        "Defending player reveals the top card of their library and puts it into their hand if it's a land card",
    ),
    (
        "DestroyAndDamageController",
        "Destroy the target and deal damage to its controller",
    ),
    (
        "SearchLandsForDamage",
        "You may search your library for up to that many land cards and put them onto the battlefield tapped",
    ),
    (
        "ReturnIfManaValueAtMostX",
        "Return target artifact or enchantment card with mana value X or less from your graveyard to the battlefield",
    ),
];

/// What the first effect of "[first]. Its controller [then]." does to the
/// target.
const TARGET_ACTIONS: [(&str, &str); 3] = [
    ("Destroy", "Destroy the target"),
    ("Exile", "Exile the target"),
    ("Bounce", "Return the target to its owner's hand"),
];

/// What the controller of the target does in "[first]. Its controller
/// [then].".
const CONTROLLER_ACTIONS: [(&str, &str); 4] = [
    ("SearchLibrary", "searches their library"),
    ("GainLife", "gains life"),
    ("DrawCards", "draws cards"),
    ("CreateToken", "creates a token"),
];

/// The possessive of the player a graveyard effect names.
const GRAVEYARD_OWNERS: [(PlayerSpec, &str); 3] = [
    (PlayerSpec::Controller, "your"),
    (PlayerSpec::Opponent, "each opponent's"),
    (PlayerSpec::Each, "each player's"),
];
const TARGET_PLAYER_POSSESSIVE: &str = "target player's";

/// The player who chooses a permanent, with the verb in agreement.
const CHOOSERS: [(PlayerSpec, &str); 3] = [
    (PlayerSpec::Controller, "You choose"),
    (PlayerSpec::Opponent, "Each opponent chooses"),
    (PlayerSpec::Each, "Each player chooses"),
];
const TARGET_PLAYER_CHOOSES: &str = "Target player chooses";

const OBJECT_ACTIONS: [(ObjectAction, &str); 4] = [
    (ObjectAction::Sacrifice, "sacrifice"),
    (ObjectAction::ReturnToHand, "return to its owner's hand"),
    (ObjectAction::Warp, "exile"),
    (ObjectAction::Exile, "exile"),
];

const DURATIONS: [(DurationKind, &str); 3] = [
    (DurationKind::UntilEndOfTurn, " until end of turn"),
    (DurationKind::UntilNextTurn, " until your next turn"),
    (
        DurationKind::UntilEndOfNextTurn,
        " until the end of your next turn",
    ),
];

/// What a continuous effect does when its modification has no sentence.
const CHANGES_CHARACTERISTICS: &str = "Change the characteristics of a permanent";

#[derive(Clone, Copy, PartialEq, Eq)]
enum DurationKind {
    UntilEndOfTurn,
    UntilNextTurn,
    UntilEndOfNextTurn,
    Other,
}

impl From<&Duration> for DurationKind {
    fn from(duration: &Duration) -> Self {
        match duration {
            Duration::UntilEndOfTurn => Self::UntilEndOfTurn,
            Duration::UntilNextTurn(_) => Self::UntilNextTurn,
            Duration::UntilEndOfNextTurn { .. } => Self::UntilEndOfNextTurn,
            Duration::WhileSourceOnBattlefield | Duration::Indefinite => Self::Other,
        }
    }
}

fn lookup<K: PartialEq, const N: usize>(
    table: &[(K, &'static str); N],
    key: &K,
) -> Option<&'static str> {
    table
        .iter()
        .find(|(entry, _)| entry == key)
        .map(|(_, text)| *text)
}

/// What an activated ability's effect does, for the player who reads the
/// ability. An effect with no sentence is named in plain words, such as
/// "For each".
pub(crate) fn effect_label(effect: &Effect) -> String {
    effect_sentence(effect).unwrap_or_else(|| capitalized(&lower_words(effect.name())))
}

/// The effect of an activated ability, with "up to one target" when the
/// ability may be activated without its target.
pub(crate) fn ability_effect_label(effect: &Effect) -> String {
    Writer::default()
        .with_optional_target(true)
        .part(effect)
        .map(|part| part.text)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| capitalized(&lower_words(effect.name())))
}

/// CR 605.1a: what a mana ability does besides adding mana, such as
/// "This permanent deals 1 damage to you". `None` when it only adds mana.
pub(crate) fn mana_side_effect_label(effect: &AbilityEffect) -> Option<String> {
    match effect {
        AbilityEffect::AddManaWithEffect { effect, .. } => Some(effect_label(effect)),
        AbilityEffect::AddMana(_)
        | AbilityEffect::AddManaConditional { .. }
        | AbilityEffect::Effect(_) => None,
    }
}

/// The effect as a sentence with no full stop. `None` when the effect, or
/// an effect inside it, has no sentence.
pub(crate) fn effect_sentence(effect: &Effect) -> Option<String> {
    Writer::default()
        .part(effect)
        .map(|part| part.text)
        .filter(|text| !text.is_empty())
}

fn named_part(effect: &Effect) -> Option<Part> {
    lookup(&EFFECT_LABELS, &effect.name()).map(Part::clause)
}

fn extended_part(writer: &mut Writer, extended: &ExtendedEffect) -> Option<Part> {
    let text = match extended {
        ExtendedEffect::Control(ControlEffect::ForTargetController { first, then, .. }) => {
            for_target_controller(writer, first, then)?
        }
        ExtendedEffect::Control(ControlEffect::LookAtTopMayTake { count, .. }) => format!(
            "Look at the top {count} cards of your library, and you may put one into your hand"
        ),
        ExtendedEffect::LivingEnd(LivingEndEffect::LookOneToHandRestToGraveyard { count }) => {
            format!(
                "Look at the top {count} cards of your library, put one into your hand and the rest into your graveyard"
            )
        }
        ExtendedEffect::LivingEnd(LivingEndEffect::Suspend { time_counters }) => format!(
            "Suspend this card with {} on it",
            counted(*time_counters, TIME_COUNTER, TIME_COUNTERS)
        ),
        ExtendedEffect::DamagePlayers { amount, player } => format!(
            "This permanent deals {} to {}",
            Quantity::of(amount)?.amount_of(DAMAGE),
            writer.player_object(player)
        ),
        ExtendedEffect::ExileGraveyard { player } => {
            format!("Exile {} graveyard", graveyard_owner(player))
        }
        ExtendedEffect::Supplemental(SupplementalEffect::ChooseControlledPermanent {
            chooser,
            action,
            ..
        }) => format!(
            "{} a permanent to {}",
            chooser_text(chooser),
            lookup(&OBJECT_ACTIONS, action).unwrap_or_default()
        ),
        ExtendedEffect::Continuous {
            target,
            modification,
            duration,
            ..
        } => {
            let duration = DurationKind::from(duration);
            let mut becoming = Becoming::default();
            if becoming.add(modification) {
                becoming.sentence(writer, target, duration)
            } else {
                format!(
                    "{}{}",
                    modification_text(modification),
                    lookup(&DURATIONS, &duration).unwrap_or_default()
                )
            }
        }
        ExtendedEffect::ContinuousUntilNextTurn { modification, .. } => match modification {
            Modification::AddTriggeredAbility(ability) => {
                let ability = Part::sentence(&ability.description).text;
                format!("Until your next turn, {}", uncapitalized(&ability))
            }
            other => format!("{} until your next turn", modification_text(other)),
        },
        ExtendedEffect::Reflexive { description, .. }
        | ExtendedEffect::DelayedTrigger { description, .. } => {
            return Some(Part::sentence(description));
        }
        ExtendedEffect::Toolbox(ToolboxEffect::MaySacrificeCreature { then, .. }) => {
            let then = writer.part(then)?;
            format!(
                "You may sacrifice a creature. When you do, {}",
                uncapitalized(&then.text)
            )
        }
        ExtendedEffect::Toolbox(ToolboxEffect::TokenThenMill { token, .. }) => {
            format!(
                "Create {}, then mill a card",
                with_article(&token_noun(token, false))
            )
        }
        ExtendedEffect::DeclareTarget { index, kinds } => {
            writer.declare(*index, kinds);
            return Some(Part::silent());
        }
        ExtendedEffect::ExileNamedCards { player } => format!(
            "Choose a card name, then search {} graveyard, hand and library for up to four cards with that name and exile them",
            writer.whose(player)
        ),
        ExtendedEffect::LookAtTopOfLibrary { player } => {
            format!("Look at the top card of {} library", writer.whose(player))
        }
        ExtendedEffect::NoMaximumHandSize { player } => {
            writer.does(player, &HAVE, "no maximum hand size")
        }
        ExtendedEffect::Attach { target } => {
            format!("Attach this permanent to {}", writer.target(target))
        }
        ExtendedEffect::Regenerate { target } => format!("Regenerate {}", writer.target(target)),
        ExtendedEffect::Blink(BlinkEffect::Adapt { count }) => format!("Adapt {count}"),
        ExtendedEffect::Ramp(RampEffect::Earthbend { counters, .. }) => {
            format!("Earthbend {counters}")
        }
        ExtendedEffect::Combo(ComboEffect::SpellsCostLessUntilNextTurn { card_types, amount }) => {
            format!(
                "Until your next turn, {} spells you cast cost {{{amount}}} less to cast",
                type_names(card_types)
            )
        }
        ExtendedEffect::Combo(ComboEffect::ImpulseDraw { count }) => format!(
            "Exile the top {} of your library. Until the end of your next turn, you may play {}",
            counted_cards(*count),
            if *count == 1 { "that card" } else { "those cards" }
        ),
        ExtendedEffect::May { effect, .. } => {
            format!("You may {}", uncapitalized(&writer.part(effect)?.text))
        }
        ExtendedEffect::Combo(ComboEffect::ExileTopMayCastFree { count, card_types }) => format!(
            "Exile the top {} cards of your library. You may cast {} spells from among them this turn without paying their mana costs",
            number_word(*count),
            type_names(card_types)
        ),
        ExtendedEffect::Combo(ComboEffect::DividedDamageAmong {
            amount,
            fewest,
            targets,
        }) => format!(
            "Deal {amount} damage divided as you choose among {}",
            target_count(*fewest, targets.len())
        ),
        other => lookup(&EFFECT_LABELS, &other.name())?.to_string(),
    };
    Some(Part::clause(text))
}

/// "one time counter" for one, and "three time counters" and so on for
/// more.
fn counted(count: u32, singular: &str, plural: &str) -> String {
    let noun = if count == 1 { singular } else { plural };
    format!("{} {noun}", number_word(count))
}

/// "card" for one, and "two cards" and so on for more.
fn counted_cards(count: u32) -> String {
    if count == 1 {
        "card".into()
    } else {
        format!("{} cards", number_word(count))
    }
}

fn type_names(card_types: &[CardType]) -> String {
    let names: Vec<String> = card_types.iter().copied().map(card_type_name).collect();
    and_list(&names)
}

/// "one or two targets", for a spell or ability that takes from `fewest`
/// to `most` targets.
fn target_count(fewest: usize, most: usize) -> String {
    let word = |count: usize| number_word(u32::try_from(count).unwrap_or(u32::MAX));
    if fewest == most {
        let noun = if most == 1 { "target" } else { "targets" };
        format!("{} {noun}", word(most))
    } else if fewest + 1 == most {
        format!("{} or {} targets", word(fewest), word(most))
    } else {
        format!("{} to {} targets", word(fewest), word(most))
    }
}

/// "Destroy the target, then its controller searches their library".
fn for_target_controller(writer: &mut Writer, first: &Effect, then: &Effect) -> Option<String> {
    let first_text = match lookup(&TARGET_ACTIONS, &first.name()) {
        Some(text) => text.to_string(),
        None => writer.part(first)?.text,
    };
    Some(match lookup(&CONTROLLER_ACTIONS, &then.name()) {
        Some(then_text) => format!("{first_text}, then its controller {then_text}"),
        None => format!(
            "{first_text}, then its controller: {}",
            uncapitalized(&writer.part(then)?.text)
        ),
    })
}

/// What a permanent becomes for a while: a manland that turns into a
/// creature, with the colors, types, size and keywords it gets.
#[derive(Default)]
struct Becoming {
    size: Option<String>,
    colors: Vec<String>,
    subtypes: Vec<String>,
    card_types: Vec<String>,
    keywords: Vec<String>,
    lost_keywords: Vec<String>,
    size_change: Option<String>,
}

impl Becoming {
    fn add(&mut self, modification: &Modification) -> bool {
        match modification {
            Modification::SetPT { power, toughness } => {
                self.size = Some(format!("{power}/{toughness}"));
            }
            Modification::SetColors(colors) => {
                self.colors = colors.iter().copied().map(color_name).collect();
            }
            Modification::AddTypes {
                card_types,
                subtypes,
                ..
            } => {
                self.subtypes.extend(subtypes.iter().cloned());
                self.card_types
                    .extend(card_types.iter().copied().map(card_type_name));
            }
            Modification::AddKeyword(keyword) => self.keywords.push(keyword_text(keyword)),
            Modification::RemoveKeyword(keyword) => {
                self.lost_keywords.push(keyword_text(keyword));
            }
            Modification::ModifyPT { power, toughness } => {
                self.size_change = Some(format!("{power:+}/{toughness:+}"));
            }
            _ => return false,
        }
        true
    }

    /// "becomes a 4/4 white and blue Elemental creature with flying and
    /// vigilance", or "gains flying" when nothing else changes.
    fn text(self) -> String {
        let mut phrases = vec![];
        let mut nouns: Vec<String> = self.size.into_iter().collect();
        if !self.colors.is_empty() {
            nouns.push(and_list(&self.colors));
        }
        nouns.extend(self.subtypes);
        nouns.extend(self.card_types);
        let keywords = and_list(&self.keywords);
        match (nouns.is_empty(), self.keywords.is_empty()) {
            (true, true) => {}
            (true, false) => phrases.push(format!("gains {keywords}")),
            (false, true) => phrases.push(format!("becomes {}", with_article(&nouns.join(" ")))),
            (false, false) => phrases.push(format!(
                "becomes {} with {keywords}",
                with_article(&nouns.join(" "))
            )),
        }
        if !self.lost_keywords.is_empty() {
            phrases.push(format!("loses {}", and_list(&self.lost_keywords)));
        }
        phrases.extend(self.size_change.map(|change| format!("gets {change}")));
        and_list(&phrases)
    }

    fn sentence(self, writer: &mut Writer, target: &TargetSpec, duration: DurationKind) -> String {
        format!(
            "{} {}{}",
            capitalized(&writer.target(target)),
            self.text(),
            lookup(&DURATIONS, &duration).unwrap_or_default()
        )
    }
}

/// One sentence for a run of continuous effects on the same objects for
/// the same time: "This permanent becomes a 4/4 white and blue Elemental
/// creature with flying and vigilance until end of turn". `None` when the
/// effects are not such a run.
fn merged_continuous(writer: &mut Writer, effects: &[Effect]) -> Option<String> {
    let continuous = continuous_effects(effects)?;
    let mut shared: Option<(&TargetSpec, DurationKind)> = None;
    let mut becoming = Becoming::default();
    for effect in continuous {
        let ExtendedEffect::Continuous {
            target,
            modification,
            duration,
            ..
        } = effect
        else {
            return None;
        };
        let this = (target, DurationKind::from(duration));
        if *shared.get_or_insert(this) != this || !becoming.add(modification) {
            return None;
        }
    }
    let (target, duration) = shared?;
    Some(becoming.sentence(writer, target, duration))
}

fn graveyard_owner(player: &PlayerSpec) -> &'static str {
    match player {
        PlayerSpec::TargetPlayer(_) => TARGET_PLAYER_POSSESSIVE,
        other => lookup(&GRAVEYARD_OWNERS, other).unwrap_or(TARGET_PLAYER_POSSESSIVE),
    }
}

fn chooser_text(chooser: &PlayerSpec) -> &'static str {
    match chooser {
        PlayerSpec::TargetPlayer(_) => TARGET_PLAYER_CHOOSES,
        other => lookup(&CHOOSERS, other).unwrap_or(TARGET_PLAYER_CHOOSES),
    }
}

/// The keyword as a card prints it. CR 702.16a, 702.14a, 702.21a: a
/// keyword with a quality, a land type or a cost names it.
fn keyword_text(keyword: &Keyword) -> String {
    match keyword {
        Keyword::Protection(quality) => format!("protection from {}", quality.to_lowercase()),
        Keyword::Landwalk(land_type) => format!("{}walk", land_type.to_lowercase()),
        Keyword::Ward(generic) => format!("ward {{{generic}}}"),
        Keyword::BlockedOnlyByAtLeast(blockers) => {
            format!("\"can't be blocked except by {blockers} or more creatures\"")
        }
        other => lower_words(&format!("{other:?}")),
    }
}

fn modification_text(modification: &Modification) -> String {
    match modification {
        Modification::AddKeyword(keyword) => format!("Give {}", keyword_text(keyword)),
        Modification::RemoveKeyword(keyword) => format!("Remove {}", keyword_text(keyword)),
        Modification::ModifyPT { power, toughness } => format!("Give {power:+}/{toughness:+}"),
        Modification::AddTypes { card_types, .. } if !card_types.is_empty() => {
            let types: Vec<String> = card_types.iter().copied().map(card_type_name).collect();
            format!("Add the {} type", types.join(" and "))
        }
        _ => CHANGES_CHARACTERISTICS.to_string(),
    }
}
