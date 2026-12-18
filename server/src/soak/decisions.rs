use rand::seq::SliceRandom;
use rand::Rng;

use crate::engine::actions::ActionError;
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
    TRAMPLE_NEEDS_LETHAL_DAMAGE,
};
use crate::store::action::GameAction;

/// Rules that a decision's bounds do not state, so a random answer within
/// the bounds can break them and the refusal is the bot's mistake.
/// - CR 702.19b: a division of trample damage that assigns damage past a
///   blocker without lethal damage on it.
const RULES_OUTSIDE_THE_BOUNDS: [&str; 1] = [TRAMPLE_NEEDS_LETHAL_DAMAGE];
const MOST_COMMON_TYPE: u32 = 0;

/// Whether the engine refused an answer for a rule that the decision's
/// bounds do not state.
pub(crate) fn breaks_unstated_rule(error: &ActionError) -> bool {
    let ActionError::Illegal(message) = error else {
        return false;
    };
    RULES_OUTSIDE_THE_BOUNDS.contains(&message.as_str())
}

/// A seeded answer within the bounds the decision states.
pub(crate) fn random_answer(rng: &mut impl Rng, decision: &PendingDecision) -> DecisionAnswer {
    match &decision.kind {
        DecisionKind::YesNo => DecisionAnswer::YesNo(rng.gen()),
        DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            allow_repeats,
            ..
        } => {
            let count = bounded_count(rng, *min, *max, legal.len(), *allow_repeats);
            let picks = if *allow_repeats {
                (0..count)
                    .filter_map(|_| legal.choose(rng).cloned())
                    .collect()
            } else {
                legal.choose_multiple(rng, count).cloned().collect()
            };
            DecisionAnswer::Objects(picks)
        }
        DecisionKind::ChooseNumber { min, max } => {
            DecisionAnswer::Number(rng.gen_range(*min..=(*max).max(*min)))
        }
        DecisionKind::ChooseMode { min, max, options } => {
            let count = bounded_count(rng, *min, *max, options.len(), false);
            let indexes: Vec<u32> = (0..).take(options.len()).collect();
            let mut modes: Vec<u32> = indexes.choose_multiple(rng, count).copied().collect();
            modes.sort_unstable();
            DecisionAnswer::Modes(modes)
        }
        DecisionKind::OrderObjects { objects } => {
            let mut order = objects.clone();
            order.shuffle(rng);
            DecisionAnswer::Order(order)
        }
    }
}

/// CR 205.3m: the creature type a land names as it enters. The engine
/// offers the most common type among the player's creature cards first.
pub(crate) fn creature_type_answer(decision: &PendingDecision) -> Option<DecisionAnswer> {
    let names_a_type = matches!(
        decision.continuation.answer,
        AnswerContinuation::Extended(ExtendedAnswer::CreatureTypeAsEnters { .. })
    );
    names_a_type.then(|| DecisionAnswer::Modes(vec![MOST_COMMON_TYPE]))
}

/// Whether the decision is the card choice of Karn's wish.
pub(crate) fn is_wish(decision: &PendingDecision) -> bool {
    matches!(
        decision.continuation.answer,
        AnswerContinuation::Extended(ExtendedAnswer::WishForArtifact)
    )
}

/// One of the cards the wish offers. `None` when it offers nothing.
pub(crate) fn wish_answer(
    rng: &mut impl Rng,
    decision: &PendingDecision,
) -> Option<DecisionAnswer> {
    let DecisionKind::ChooseObjects { legal, .. } = &decision.kind else {
        return None;
    };
    let card = legal.choose(rng)?.clone();
    Some(DecisionAnswer::Objects(vec![card]))
}

/// The smallest answer: the first `min` choices in the engine's order.
/// `None` when a choice that allows repeats has fewer than `min` choices,
/// since the first of each is then too short an answer.
pub(crate) fn minimal_answer(decision: &PendingDecision) -> Option<DecisionAnswer> {
    let take = |min: u32| usize::try_from(min).unwrap_or(usize::MAX);
    Some(match &decision.kind {
        DecisionKind::YesNo => DecisionAnswer::YesNo(false),
        DecisionKind::ChooseObjects {
            min,
            legal,
            allow_repeats,
            ..
        } => {
            if *allow_repeats && legal.len() < take(*min) {
                return None;
            }
            DecisionAnswer::Objects(legal.iter().take(take(*min)).cloned().collect())
        }
        DecisionKind::ChooseNumber { min, .. } => DecisionAnswer::Number(*min),
        DecisionKind::ChooseMode { min, .. } => DecisionAnswer::Modes((0..*min).collect()),
        DecisionKind::OrderObjects { objects } => DecisionAnswer::Order(objects.clone()),
    })
}

/// For a choice that allows repeats, the first choice `min` times. A
/// division of combat damage that gives every point to the first blocker
/// needs no lethal damage on the other blockers (CR 510.1c), and the
/// minimal answer, which spreads the points, can need it.
pub(crate) fn repeated_first_answer(decision: &PendingDecision) -> Option<DecisionAnswer> {
    let DecisionKind::ChooseObjects {
        min,
        legal,
        allow_repeats: true,
        ..
    } = &decision.kind
    else {
        return None;
    };
    let first = legal.first()?;
    let count = usize::try_from(*min).unwrap_or(usize::MAX);
    Some(DecisionAnswer::Objects(vec![first.clone(); count]))
}

/// Sends `answer` the way the game handler does: targets for a triggered
/// ability go through the target action.
pub(crate) fn submit(
    state: &mut GameState,
    decision: &PendingDecision,
    answer: DecisionAnswer,
) -> Result<(), ActionError> {
    GameAction::MakeChoice { answer }.apply(state, &decision.player_id)
}

fn bounded_count(rng: &mut impl Rng, min: u32, max: u32, available: usize, repeats: bool) -> usize {
    let to_usize = |value: u32| usize::try_from(value).unwrap_or(usize::MAX);
    let ceiling = if repeats {
        to_usize(max).min(to_usize(min).max(available))
    } else {
        to_usize(max).min(available)
    };
    let floor = to_usize(min).min(ceiling);
    rng.gen_range(floor..=ceiling)
}
