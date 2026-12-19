//! The bot's plan for Allosaurus Combo: cast Allosaurus Rider for its
//! alternative cost, then sacrifice it to Neoform or Eldritch Evolution for
//! a large creature from the library.

use std::cmp::Reverse;

use crate::engine::actions::mana_payment::can_pay_with_sources;
use crate::game::card::ObjectId;
use crate::game::casting::{CastChoice, CastWay, CostComponent};
use crate::game::effect::allosaurus::{AllosaurusEffect, AllosaurusStep};
use crate::game::effect::extended::{ExtendedAnswer, ExtendedEffect};
use crate::game::effect::ramp::RampEffect;
use crate::game::effect::Effect;
use crate::game::mana::{Color, ManaCost, ManaPool};
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::{
    AnswerContinuation, DecisionAnswer, DecisionKind, GameState, PendingDecision,
};
use crate::game::zone::ZoneType;

/// A player whose cards include this one plays the plan.
const PLAN_CARD: &str = "Allosaurus Rider";
/// The creatures a sacrifice spell looks for, best first.
const PAYOFFS: [&str; 4] = [
    "Ureni, the Song Unending",
    "Ghalta, Stampede Tyrant",
    "Griselbrand",
    "Atraxa, Grand Unifier",
];
/// The cards a search that puts a card into the hand looks for, best first.
const TUTOR_TARGETS: [&str; 1] = [PLAN_CARD];
/// The order in which the plan exiles cards from the hand for an
/// alternative cost: unlisted cards first, then these, the most valuable
/// last.
const KEPT_LONGEST: [&str; 12] = [
    "Nourishing Shoal",
    "Hooting Mandrills",
    "Veil of Summer",
    "Summoner's Pact",
    "Disciple of Freyalise",
    "Generous Ent",
    "Endurance",
    "Planar Genesis",
    "Allosaurus Rider",
    "Ghalta, Stampede Tyrant",
    "Neoform",
    "Eldritch Evolution",
];
/// Cards the plan keeps for an alternative cost, and the life total at or
/// below which it casts them.
const HELD_UNTIL_LOW_LIFE: [(&str, i32); 1] = [("Nourishing Shoal", 5)];

pub(crate) fn plays_the_plan(state: &GameState, player: &str) -> bool {
    state
        .objects
        .values()
        .any(|card| card.owner == player && card.definition.name == PLAN_CARD)
}

fn name_of(state: &GameState, object_id: ObjectId) -> Option<&str> {
    state
        .objects
        .get(&object_id)
        .map(|card| card.definition.name.as_str())
}

fn mana_value_of(state: &GameState, object_id: ObjectId) -> u32 {
    state
        .objects
        .get(&object_id)
        .and_then(|card| card.definition.mana_cost.as_ref())
        .map_or(0, ManaCost::mana_value)
}

/// CR 117.1d: the mana a delayed "pay or lose the game" trigger of `effect`
/// asks for, such as a pact's upkeep payment.
fn pay_or_lose_cost(effect: &Effect) -> Option<&ManaCost> {
    match effect {
        Effect::Sequence(effects) => effects.iter().find_map(pay_or_lose_cost),
        Effect::Extended(extended) => match extended.as_ref() {
            ExtendedEffect::DelayedTrigger { effect, .. } => pay_or_lose_cost(effect),
            ExtendedEffect::Ramp(RampEffect::PayManaOrLose { cost }) => Some(cost),
            _ => None,
        },
        _ => None,
    }
}

/// The `plus` and `exact` of a spell that searches for a creature by the
/// mana value of the creature sacrificed to cast it.
fn sacrifice_search(effect: &Effect) -> Option<(u32, bool)> {
    match effect {
        Effect::Sequence(effects) => effects.iter().find_map(sacrifice_search),
        Effect::Extended(extended) => match extended.as_ref() {
            ExtendedEffect::Allosaurus(AllosaurusEffect::SearchBySacrificedManaValue {
                plus,
                exact,
                ..
            }) => Some((*plus, *exact)),
            _ => None,
        },
        _ => None,
    }
}

fn spell_effect(state: &GameState, object_id: ObjectId) -> Option<&Effect> {
    state
        .objects
        .get(&object_id)?
        .definition
        .spell_effect
        .as_ref()
}

/// Whether the player could pay every pending "pay or lose" trigger and
/// `extra` once the permanents they control untap. CR 500.4: the mana pool
/// empties before then.
fn can_pay_next_upkeep(state: &GameState, player: &str, extra: &ManaCost) -> bool {
    let mut total = extra.clone();
    let delayed = state
        .continuous_effects
        .delayed_triggers()
        .iter()
        .filter(|trigger| trigger.controller == player)
        .filter_map(|trigger| pay_or_lose_cost(&trigger.effect));
    let on_the_stack = state
        .stack
        .entries()
        .iter()
        .filter(|entry| entry.controller == player)
        .filter_map(|entry| match entry.kind {
            StackEntryKind::Spell { object_id } => spell_effect(state, object_id),
            StackEntryKind::Ability { .. } => None,
        })
        .filter_map(pay_or_lose_cost);
    for cost in delayed.chain(on_the_stack) {
        total.symbols.extend(cost.symbols.iter().copied());
    }
    let mut untapped = state.clone();
    if let Some(next_upkeep) = untapped.get_player_mut(player) {
        next_upkeep.mana_pool = ManaPool::default();
    }
    for object_id in &state.battlefield {
        if let Some(card) = untapped.objects.get_mut(object_id) {
            if card.controller() == player {
                card.tapped = false;
            }
        }
    }
    can_pay_with_sources(&untapped, player, &total)
}

fn payoff_rank(name: &str) -> Option<usize> {
    PAYOFFS.iter().position(|payoff| *payoff == name)
}

/// The best payoff in the library that sacrificing a creature of
/// `mana_value` finds, as its rank in `PAYOFFS`.
fn reachable_payoff(
    state: &GameState,
    player: &str,
    mana_value: u32,
    search: (u32, bool),
) -> Option<usize> {
    let (plus, exact) = search;
    let most = mana_value.saturating_add(plus);
    state
        .player_zones
        .get(player)?
        .library
        .iter()
        .filter(|card| {
            let found = mana_value_of(state, **card);
            found <= most && (!exact || found == most)
        })
        .filter_map(|card| name_of(state, *card).and_then(payoff_rank))
        .min()
}

/// The creature to sacrifice for a search of `search`: the one that finds
/// the best payoff, the highest mana value first. `None` when none finds
/// a payoff.
fn best_sacrifice(
    state: &GameState,
    player: &str,
    candidates: &[ObjectId],
    search: (u32, bool),
) -> Option<ObjectId> {
    candidates
        .iter()
        .filter(|candidate| name_of(state, **candidate).and_then(payoff_rank).is_none())
        .filter_map(|candidate| {
            let mana_value = mana_value_of(state, *candidate);
            reachable_payoff(state, player, mana_value, search)
                .map(|rank| (rank, Reverse(mana_value), *candidate))
        })
        .min()
        .map(|(.., candidate)| candidate)
}

fn creatures_of(state: &GameState, player: &str) -> Vec<ObjectId> {
    state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.objects[object_id].controller() == player
                && state
                    .effective_card(*object_id)
                    .is_some_and(|card| card.is_creature())
        })
        .collect()
}

fn hand_of(state: &GameState, player: &str) -> Vec<ObjectId> {
    state
        .player_zones
        .get(player)
        .map(|zones| zones.hand.iter().copied().collect())
        .unwrap_or_default()
}

fn can_pay_mana_cost(state: &GameState, player: &str, object_id: ObjectId) -> bool {
    state
        .objects
        .get(&object_id)
        .and_then(|card| card.definition.mana_cost.as_ref())
        .is_some_and(|cost| can_pay_with_sources(state, player, cost))
}

/// How many cards the alternative cost of `object_id` exiles from the
/// hand, and of which colors.
fn pitch_cost(state: &GameState, object_id: ObjectId) -> Option<(usize, Vec<Color>)> {
    let casting = &state.objects.get(&object_id)?.definition.casting;
    casting.alternative_costs.iter().find_map(|alternative| {
        let colors: Vec<&Vec<Color>> = alternative
            .components
            .iter()
            .filter_map(|component| match component {
                CostComponent::ExileFromHand { colors } => Some(colors),
                _ => None,
            })
            .collect();
        let first = (*colors.first()?).clone();
        Some((colors.len(), first))
    })
}

fn has_a_color(state: &GameState, object_id: ObjectId, colors: &[Color]) -> bool {
    state.objects.get(&object_id).is_some_and(|card| {
        card.definition
            .colors
            .iter()
            .any(|color| colors.contains(color))
    })
}

/// Whether casting the creature `object_id` for its alternative cost
/// leaves a sacrifice spell in the hand that the player can cast this turn
/// and that finds a payoff with it.
fn sets_up_a_sacrifice(state: &GameState, player: &str, object_id: ObjectId) -> bool {
    let Some((pitched, colors)) = pitch_cost(state, object_id) else {
        return false;
    };
    let hand: Vec<ObjectId> = hand_of(state, player)
        .into_iter()
        .filter(|card| *card != object_id)
        .collect();
    let mana_value = mana_value_of(state, object_id);
    hand.iter().any(|spell| {
        let Some(search) = spell_effect(state, *spell).and_then(sacrifice_search) else {
            return false;
        };
        let fodder = hand
            .iter()
            .filter(|card| *card != spell && has_a_color(state, **card, &colors))
            .count();
        fodder >= pitched
            && reachable_payoff(state, player, mana_value, search).is_some()
            && can_pay_mana_cost(state, player, *spell)
    })
}

/// Whether the plan keeps `object_id` in the hand for now:
/// - Allosaurus Rider, until a sacrifice spell can follow it this turn or
///   the player can pay its mana cost,
/// - a pact whose upkeep payment the player could not make,
/// - a sacrifice spell when no creature the player controls finds a payoff,
/// - a card held for an alternative cost while the player's life is high.
pub(crate) fn holds_back(state: &GameState, player: &str, object_id: ObjectId) -> bool {
    if !plays_the_plan(state, player) {
        return false;
    }
    if name_of(state, object_id) == Some(PLAN_CARD) {
        return !can_pay_mana_cost(state, player, object_id)
            && !sets_up_a_sacrifice(state, player, object_id);
    }
    let Some(effect) = spell_effect(state, object_id) else {
        return false;
    };
    if let Some(cost) = pay_or_lose_cost(effect) {
        return !can_pay_next_upkeep(state, player, cost);
    }
    if let Some(search) = sacrifice_search(effect) {
        return best_sacrifice(state, player, &creatures_of(state, player), search).is_none();
    }
    let life = state
        .get_player(player)
        .map_or(0, |player| player.life_total);
    HELD_UNTIL_LOW_LIFE
        .iter()
        .any(|(name, low)| name_of(state, object_id) == Some(name) && life > *low)
}

fn objects_of(legal: &[SpellTarget]) -> Vec<ObjectId> {
    legal
        .iter()
        .filter_map(|target| match target {
            SpellTarget::Object(object_id) => Some(*object_id),
            SpellTarget::Player(_) => None,
        })
        .collect()
}

fn kept_rank(state: &GameState, object_id: ObjectId) -> usize {
    name_of(state, object_id)
        .and_then(|name| KEPT_LONGEST.iter().position(|kept| *kept == name))
        .map_or(0, |position| position + 1)
}

fn cast_answer(
    state: &GameState,
    decision: &PendingDecision,
    object_id: ObjectId,
    choice: &CastChoice,
) -> Option<DecisionAnswer> {
    match (choice, &decision.kind) {
        (CastChoice::Way { ways }, _) => ways
            .iter()
            .position(|way| matches!(way, CastWay::Alternative(_)))
            .and_then(|index| u32::try_from(index).ok())
            .map(|index| DecisionAnswer::Modes(vec![index])),
        (CastChoice::CostObjects, DecisionKind::ChooseObjects { min, legal, .. }) => {
            let mut cards = objects_of(legal);
            cards.sort_by_key(|card| kept_rank(state, *card));
            cards.truncate(usize::try_from(*min).ok()?);
            Some(DecisionAnswer::Objects(
                cards.into_iter().map(SpellTarget::Object).collect(),
            ))
        }
        (CastChoice::Sacrifice, DecisionKind::ChooseObjects { legal, .. }) => {
            let search = sacrifice_search(spell_effect(state, object_id)?)?;
            let creature = best_sacrifice(state, &decision.player_id, &objects_of(legal), search)?;
            Some(DecisionAnswer::Objects(vec![SpellTarget::Object(creature)]))
        }
        _ => None,
    }
}

/// The option of a library search that the plan takes. `None` when the
/// decision is not a search or finds none of the plan's cards.
fn search_answer(decision: &PendingDecision, options: &[Effect]) -> Option<DecisionAnswer> {
    let destination = options.iter().find_map(|option| match option {
        Effect::SearchStep(search) | Effect::SearchPlace { search, .. } => Some(search.destination),
        _ => None,
    })?;
    let DecisionKind::ChooseMode { options: names, .. } = &decision.kind else {
        return None;
    };
    let wanted: &[&str] = if destination == ZoneType::Battlefield {
        &PAYOFFS
    } else {
        &TUTOR_TARGETS
    };
    wanted
        .iter()
        .find_map(|name| names.iter().position(|option| option == name))
        .and_then(|index| u32::try_from(index).ok())
        .map(|index| DecisionAnswer::Modes(vec![index]))
}

fn is_pay_or_lose(yes: &[Effect]) -> bool {
    yes.iter().any(|effect| {
        matches!(
            effect,
            Effect::Extended(extended)
                if matches!(
                    extended.as_ref(),
                    ExtendedEffect::Ramp(RampEffect::PayManaElseLose { .. })
                )
        )
    })
}

/// The answer the plan gives to `decision`. `None` when the player does
/// not play the plan or the plan leaves the choice to the bot.
pub(crate) fn plan_answer(state: &GameState, decision: &PendingDecision) -> Option<DecisionAnswer> {
    if !plays_the_plan(state, &decision.player_id) {
        return None;
    }
    match &decision.continuation.answer {
        AnswerContinuation::YesNo { yes, .. } if is_pay_or_lose(yes) => {
            Some(DecisionAnswer::YesNo(true))
        }
        AnswerContinuation::ChooseOptions { options } => search_answer(decision, options),
        AnswerContinuation::Extended(ExtendedAnswer::Cast { request, choice }) => {
            cast_answer(state, decision, request.object_id, choice)
        }
        AnswerContinuation::Extended(ExtendedAnswer::Allosaurus(
            AllosaurusStep::CreaturesFromHand,
        )) => {
            let DecisionKind::ChooseObjects { legal, .. } = &decision.kind else {
                return None;
            };
            Some(DecisionAnswer::Objects(legal.clone()))
        }
        _ => None,
    }
}
