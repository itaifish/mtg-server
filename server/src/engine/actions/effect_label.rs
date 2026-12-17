use crate::game::continuous::{Duration, Modification};
use crate::game::effect::control::ControlEffect;
use crate::game::effect::extended::{ExtendedEffect, ObjectAction};
use crate::game::effect::living_end::LivingEndEffect;
use crate::game::effect::supplemental::SupplementalEffect;
use crate::game::effect::{Effect, PlayerSpec};
use crate::game::keyword::Keyword;

/// What an effect does, for effects whose name does not read as plain
/// English once the client splits it into words. "ForTargetController"
/// would read "For target controller".
const EFFECT_LABELS: [(&str, &str); 24] = [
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
    ("Exile", "Exile the target"),
    (
        "ReturnSourceFromGraveyard",
        "Return this card from your graveyard to the battlefield",
    ),
    ("TokenThenMill", "Create a creature token, then mill a card"),
    ("MaySacrificeCreature", "You may sacrifice a creature"),
    (
        "LoseLifePerCreatureCardInGraveyard",
        "Each opponent loses life equal to the number of creature cards in your graveyard",
    ),
    ("RingTemptsYou", "The Ring tempts you"),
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

/// "FirstStrike" becomes "first strike".
fn words(name: &str) -> String {
    let mut text = String::with_capacity(name.len() + 4);
    for (index, character) in name.chars().enumerate() {
        if character.is_uppercase() && index > 0 {
            text.push(' ');
        }
        text.extend(character.to_lowercase());
    }
    text
}

/// What an activated ability's effect does, for the player who reads the
/// ability. An effect with no sentence keeps its name, such as
/// "DrawCards", which the client shows as "Draw cards".
pub(crate) fn effect_label(effect: &Effect) -> String {
    let Effect::Extended(extended) = effect else {
        return named_label(effect);
    };
    match extended.as_ref() {
        ExtendedEffect::Control(ControlEffect::ForTargetController { first, then, .. }) => {
            for_target_controller(first, then)
        }
        ExtendedEffect::Control(ControlEffect::LookAtTopMayTake { count, .. }) => format!(
            "Look at the top {count} cards of your library, and you may put one into your hand"
        ),
        ExtendedEffect::LivingEnd(LivingEndEffect::LookOneToHandRestToGraveyard { count }) => {
            format!(
                "Look at the top {count} cards of your library, put one into your hand and the rest into your graveyard"
            )
        }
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
            modification,
            duration,
            ..
        } => format!(
            "{}{}",
            modification_text(modification),
            lookup(&DURATIONS, &DurationKind::from(duration)).unwrap_or_default()
        ),
        _ => named_label(effect),
    }
}

fn named_label(effect: &Effect) -> String {
    let name = effect.name();
    lookup(&EFFECT_LABELS, &name).unwrap_or(name).to_string()
}

/// "Destroy the target, then its controller searches their library".
fn for_target_controller(first: &Effect, then: &Effect) -> String {
    let first_text =
        lookup(&TARGET_ACTIONS, &first.name()).map_or_else(|| effect_label(first), str::to_string);
    match lookup(&CONTROLLER_ACTIONS, &then.name()) {
        Some(then_text) => format!("{first_text}, then its controller {then_text}"),
        None => format!(
            "{first_text}, then its controller: {}",
            words(&effect_label(then))
        ),
    }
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
        other => words(&format!("{other:?}")),
    }
}

fn modification_text(modification: &Modification) -> String {
    match modification {
        Modification::AddKeyword(keyword) => format!("Give {}", keyword_text(keyword)),
        Modification::RemoveKeyword(keyword) => format!("Remove {}", keyword_text(keyword)),
        Modification::ModifyPT { power, toughness } => format!("Give {power:+}/{toughness:+}"),
        Modification::AddTypes { card_types, .. } if !card_types.is_empty() => {
            let types: Vec<String> = card_types
                .iter()
                .map(|card_type| words(&format!("{card_type:?}")))
                .collect();
            format!("Add the {} type", types.join(" and "))
        }
        _ => CHANGES_CHARACTERISTICS.to_string(),
    }
}
