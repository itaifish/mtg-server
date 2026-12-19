//! The bot's storm sequencing: set up with cost reducers and rituals before
//! it casts a storm spell.

use crate::engine::actions::cast::splice_candidates;
use crate::game::card::ObjectId;
use crate::game::casting::CastChoice;
use crate::game::effect::combo::ComboEffect;
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect};
use crate::game::effect::Effect;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaCost;
use crate::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};

/// Cast these first: they add mana or cards, so a ritual chain can pay for
/// the next spell.
const MANA_SETUP_SPELLS: [&str; 6] = [
    "Desperate Ritual",
    "Manamorphose",
    "Pyretic Ritual",
    "Reckless Impulse",
    "Twinned Vision",
    "Wrenn's Resolve",
];
/// Cast these after the mana spells: they add cards or reduce costs, so the
/// storm count is higher when the storm spell is cast.
const OTHER_SETUP_SPELLS: [&str; 5] = [
    "Artist's Talent",
    "Hex Magic",
    "Ral, Monsoon Mage",
    "Ruby Medallion",
    "Valakut Awakening",
];

/// The sideboard cards a storm player wishes for. `None` when the decision is
/// not the card choice of Wish.
pub(crate) fn wish_answer(decision: &PendingDecision) -> Option<DecisionAnswer> {
    let AnswerContinuation::ChooseOptions { options } = &decision.continuation.answer else {
        return None;
    };
    let is_outside_game_choice = options.iter().any(|option| {
        matches!(
            option,
            Effect::Extended(effect)
                if matches!(
                    effect.as_ref(),
                    ExtendedEffect::Combo(ComboEffect::BringFromOutside { .. })
                )
        )
    });
    if !is_outside_game_choice {
        return None;
    }
    let DecisionKind::ChooseMode { options, .. } = &decision.kind else {
        return None;
    };
    STORM_WISH_TARGETS
        .iter()
        .find_map(|name| {
            options
                .iter()
                .position(|option| option == name)
                .and_then(|index| u32::try_from(index).ok())
        })
        .map(|index| DecisionAnswer::Modes(vec![index]))
}

const STORM_WISH_TARGETS: [&str; 2] = ["Grapeshot", "Empty the Warrens"];

/// 0 is mana, 1 is other setup, 2 is the storm spell, and 3 is anything
/// else. A deck with no storm spell keeps its normal order.
pub(crate) fn cast_order(state: &GameState, object_id: ObjectId) -> u8 {
    let Some(card) = state.objects.get(&object_id) else {
        return 3;
    };
    let name = card.definition.name.as_str();
    if card.definition.keywords.contains_key(&Keyword::Storm) {
        return 2;
    }
    if MANA_SETUP_SPELLS.contains(&name) {
        return 0;
    }
    if OTHER_SETUP_SPELLS.contains(&name) {
        return 1;
    }
    3
}

pub(crate) fn is_storm_spell(state: &GameState, object_id: ObjectId) -> bool {
    state
        .objects
        .get(&object_id)
        .is_some_and(|card| card.definition.keywords.contains_key(&Keyword::Storm))
}

/// CR 702.47a: the cards the bot splices onto `object_id`, and the cost
/// with their splice costs added. Each card it can splice in this deck adds
/// more mana than its splice cost, so splicing all of them helps when the
/// bot can pay. `None` when no card in the hand splices onto the spell.
pub(crate) fn splice_plan(
    state: &GameState,
    player: &str,
    object_id: ObjectId,
    cost: &ManaCost,
) -> Option<(Vec<ObjectId>, ManaCost)> {
    let definition = &state.objects.get(&object_id)?.definition;
    let spliced = splice_candidates(state, player, object_id, definition);
    if spliced.is_empty() {
        return None;
    }
    let mut total = cost.clone();
    for card in &spliced {
        let splice = state
            .objects
            .get(card)?
            .definition
            .casting
            .splice
            .as_ref()?;
        total.symbols.extend(splice.cost.symbols.iter().copied());
    }
    Some((spliced, total))
}

/// The most cards the splice decision of a cast allows. `None` when the
/// decision is another one.
pub(crate) fn splice_answer(decision: &PendingDecision) -> Option<DecisionAnswer> {
    let AnswerContinuation::Extended(ExtendedAnswer::Cast {
        choice: CastChoice::Splice,
        ..
    }) = &decision.continuation.answer
    else {
        return None;
    };
    let DecisionKind::ChooseObjects { max, legal, .. } = &decision.kind else {
        return None;
    };
    let most = usize::try_from(*max).unwrap_or(usize::MAX);
    Some(DecisionAnswer::Objects(
        legal.iter().take(most).cloned().collect(),
    ))
}
