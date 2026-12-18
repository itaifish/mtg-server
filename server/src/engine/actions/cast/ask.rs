use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{
    CastChoice, CastRequest, CastWay, CastingRules, ExileRequirement, Modes,
};
use crate::game::effect::extended::ExtendedAnswer;
use crate::game::mana::{ManaCost, ManaSymbol};
use crate::game::stack::SpellTarget;
use crate::game::state::{
    AnswerContinuation, Continuation, DecisionKind, GameState, PendingDecision,
};

use super::super::legality::{
    choosable_modes, illegal, retrace_applies, TOO_FEW_MODES, UNANNOUNCED_X,
};
use super::super::ActionError;
use super::convoke::convoke_creatures;
use super::cost::pool_total;

/// CR 601.2b: a spell is cast for one cost.
const ONE_WAY: u32 = 1;
/// CR 702.138a, 701.59a: a cost of "any number of cards" that add up to
/// something takes at least one card.
const ONE_CARD: u32 = 1;
const HAND_EXILE_PROMPT: &str = "Choose a card to exile from your hand for the cost";
const MANA_COST_LABEL: &str = "Mana cost";
/// CR 702.81a: "You may cast this card from your graveyard by discarding a
/// land card as an additional cost to cast it."
const RETRACE_WAY: &str = "Retrace {cost}, cast from your graveyard by discarding a land card";
const COST_PLACEHOLDER: &str = "{cost}";
const WAY_PROMPT: &str = "Choose how to cast the spell";
const MODE_PROMPT: &str = "Choose the modes of the spell";
const OPTIONAL_COST_PROMPT: &str = "Choose the optional costs to pay";
const COST_OBJECTS_PROMPT: &str = "Choose the cards to exile for the cost";
const X_PROMPT: &str = "Choose the value of X";
const IMPROVISE_PROMPT: &str = "Choose artifacts to tap for improvise";
const CONVOKE_PROMPT: &str = "Choose creatures to tap for convoke";
const SACRIFICE_PROMPT: &str = "Choose the permanents to sacrifice for the cost";
const CASUALTY_PROMPT: &str = "Sacrifice a creature for casualty?";
const REPLICATE_PROMPT: &str = "Choose how many times to pay the replicate cost";
const SPLICE_PROMPT: &str = "Choose cards to reveal from your hand and splice onto the spell";
const DISCARD_PROMPT: &str = "Choose the cards to discard for the cost";
/// A bound on the replicate count of a cost with no mana value.
const MAX_FREE_REPLICATES: u32 = 0;

pub(super) fn ask_way(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    definition: &CardDefinition,
    ways: Vec<CastWay>,
) {
    let by_retrace = retrace_applies(state, player_id, request.object_id);
    let options = ways
        .iter()
        .filter_map(|way| match way {
            CastWay::Normal if by_retrace => definition
                .mana_cost
                .as_ref()
                .map(|cost| RETRACE_WAY.replace(COST_PLACEHOLDER, &cost.to_string())),
            CastWay::Normal => definition
                .mana_cost
                .as_ref()
                .map(|cost| format!("{MANA_COST_LABEL} {cost}")),
            CastWay::Alternative(index) => definition
                .casting
                .alternative_costs
                .get(*index)
                .map(|cost| cost.text()),
        })
        .collect();
    let kind = DecisionKind::ChooseMode {
        min: ONE_WAY,
        max: ONE_WAY,
        options,
    };
    let choice = CastChoice::Way { ways };
    ask(state, player_id, request, choice, kind, WAY_PROMPT.into())
}

/// CR 700.2a: the caster is offered only the modes that can be chosen.
pub(super) fn ask_modes(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    modes: &Modes,
) -> Result<(), ActionError> {
    let x = request.x.unwrap_or(UNANNOUNCED_X);
    let offered = choosable_modes(state, player_id, modes, x);
    let offered_count = u32::try_from(offered.len()).unwrap_or(u32::MAX);
    if offered_count < modes.min {
        return Err(illegal(TOO_FEW_MODES));
    }
    let kind = DecisionKind::ChooseMode {
        min: modes.min,
        max: modes.max.min(offered_count),
        options: offered
            .iter()
            .filter_map(|index| modes.options.get(*index as usize))
            .map(|mode| mode.label.clone())
            .collect(),
    };
    let choice = CastChoice::OfferedModes { offered };
    ask(state, player_id, request, choice, kind, MODE_PROMPT.into());
    Ok(())
}

pub(super) fn ask_optional_costs(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    rules: &CastingRules,
    indexes: Vec<u32>,
) {
    let options: Vec<String> = indexes
        .iter()
        .filter_map(|index| rules.additional_costs.get(*index as usize))
        .map(|cost| match &cost.mana {
            Some(mana) => format!("{} {mana}", cost.label),
            None => cost.label.clone(),
        })
        .collect();
    let kind = DecisionKind::ChooseMode {
        min: 0,
        max: u32::try_from(options.len()).unwrap_or(u32::MAX),
        options,
    };
    let choice = CastChoice::OptionalCosts { indexes };
    let prompt = OPTIONAL_COST_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

pub(super) fn ask_cost_objects(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    requirement: ExileRequirement,
) {
    let legal: Vec<SpellTarget> = state
        .player_zones
        .get(player_id)
        .map(|zones| {
            zones
                .graveyard
                .iter()
                .filter(|card| **card != request.object_id)
                .copied()
                .map(SpellTarget::Object)
                .collect()
        })
        .unwrap_or_default();
    let available = u32::try_from(legal.len()).unwrap_or(u32::MAX);
    let (min, max) = match requirement {
        ExileRequirement::Count(count) => (count, count),
        ExileRequirement::UpTo(count) => (0, count.min(available)),
        ExileRequirement::CardTypes(_) | ExileRequirement::TotalManaValue(_) => {
            (ONE_CARD, available)
        }
    };
    let kind = DecisionKind::ChooseObjects {
        min,
        max,
        legal,
        reveal_hidden: false,
        allow_repeats: false,
    };
    let choice = CastChoice::CostObjects;
    let prompt = COST_OBJECTS_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// CR 702.153a: the optional casualty sacrifice. The answer is one
/// creature, or nothing when the caster declines.
pub(super) fn ask_casualty(state: &mut GameState, player_id: &str, request: CastRequest) {
    let legal = state
        .battlefield
        .iter()
        .copied()
        .filter(|object_id| {
            state.objects.get(object_id).is_some_and(|card| {
                card.controller() == player_id
                    && state
                        .effective_card(*object_id)
                        .is_some_and(|card| card.is_creature())
            })
        })
        .map(SpellTarget::Object)
        .collect();
    let kind = DecisionKind::ChooseObjects {
        min: 0,
        max: 1,
        legal,
        reveal_hidden: false,
        allow_repeats: false,
    };
    let choice = CastChoice::Casualty;
    let prompt = CASUALTY_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// CR 601.2b: the caster announces X. The mana in the pool, shared among
/// the {X} symbols of `cost`, is the most that X can be.
pub(super) fn ask_x(state: &mut GameState, player_id: &str, request: CastRequest, cost: &ManaCost) {
    let purpose = state.spell_purpose(request.object_id);
    let x_symbols = cost
        .symbols
        .iter()
        .filter(|symbol| **symbol == ManaSymbol::X)
        .count();
    let x_symbols = u32::try_from(x_symbols).unwrap_or(u32::MAX).max(1);
    // CR 702.51a: each creature that can convoke pays for one mana.
    let convokes = state
        .objects
        .get(&request.object_id)
        .is_some_and(|card| card.definition.casting.convoke);
    let helpers = if convokes {
        u32::try_from(convoke_creatures(state, player_id).len()).unwrap_or(u32::MAX)
    } else {
        0
    };
    let max = state.get_player(player_id).map_or(0, |player| {
        pool_total(&player.mana_pool, &purpose).saturating_add(helpers)
    }) / x_symbols;
    let kind = DecisionKind::ChooseNumber { min: 0, max };
    ask(
        state,
        player_id,
        request,
        CastChoice::X,
        kind,
        X_PROMPT.into(),
    )
}

/// CR 119.4, 601.2b: an X that is paid in life, such as Toxic Deluge's, is
/// at most the caster's life total.
pub(super) fn ask_life_x(state: &mut GameState, player_id: &str, request: CastRequest) {
    let max = state.get_player(player_id).map_or(0, |player| {
        u32::try_from(player.life_total.max(0)).unwrap_or(0)
    });
    let kind = DecisionKind::ChooseNumber { min: 0, max };
    ask(
        state,
        player_id,
        request,
        CastChoice::X,
        kind,
        X_PROMPT.into(),
    )
}

/// CR 702.126a: the caster may tap up to `most` of `candidates`.
pub(super) fn ask_improvise(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    most: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: 0,
        max: most,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: false,
        allow_repeats: false,
    };
    let choice = CastChoice::Improvise;
    let prompt = IMPROVISE_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// CR 702.51a: the caster may tap up to `most` of `candidates`.
pub(super) fn ask_convoke(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    most: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: 0,
        max: most,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: false,
        allow_repeats: false,
    };
    ask(
        state,
        player_id,
        request,
        CastChoice::Convoke,
        kind,
        CONVOKE_PROMPT.into(),
    )
}

/// CR 701.21a: the caster chooses `count` of `candidates` to sacrifice.
pub(super) fn ask_sacrifice(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    count: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: count,
        max: count,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: false,
        allow_repeats: false,
    };
    let choice = CastChoice::Sacrifice;
    let prompt = SACRIFICE_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// The caster chooses `count` of `candidates` to exile from their hand.
pub(super) fn ask_hand_exile(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    count: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: count,
        max: count,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: true,
        allow_repeats: false,
    };
    let choice = CastChoice::CostObjects;
    let prompt = HAND_EXILE_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// CR 702.47a: the caster may reveal up to `most` of `candidates`.
pub(super) fn ask_splice(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    most: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: 0,
        max: most,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: true,
        allow_repeats: false,
    };
    let prompt = SPLICE_PROMPT.into();
    ask(state, player_id, request, CastChoice::Splice, kind, prompt)
}

/// CR 701.9a: the caster chooses `count` of `candidates` to discard.
pub(super) fn ask_discard(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    candidates: &[ObjectId],
    count: u32,
) {
    let kind = DecisionKind::ChooseObjects {
        min: count,
        max: count,
        legal: candidates
            .iter()
            .copied()
            .map(SpellTarget::Object)
            .collect(),
        reveal_hidden: true,
        allow_repeats: false,
    };
    let choice = CastChoice::CostObjects;
    let prompt = DISCARD_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

/// CR 702.56a: the caster announces how many times to pay `cost`. The mana
/// in the pool bounds it.
pub(super) fn ask_replicate(
    state: &mut GameState,
    player_id: &str,
    request: CastRequest,
    cost: &ManaCost,
) {
    let purpose = state.spell_purpose(request.object_id);
    let pool = state
        .get_player(player_id)
        .map_or(0, |player| pool_total(&player.mana_pool, &purpose));
    let max = pool
        .checked_div(cost.mana_value())
        .unwrap_or(MAX_FREE_REPLICATES);
    let kind = DecisionKind::ChooseNumber { min: 0, max };
    let choice = CastChoice::Replicate;
    let prompt = REPLICATE_PROMPT.into();
    ask(state, player_id, request, choice, kind, prompt)
}

pub(super) fn ask(
    state: &mut GameState,
    player_id: &str,
    mut request: CastRequest,
    choice: CastChoice,
    kind: DecisionKind,
    prompt: String,
) {
    request.asked = true;
    state.pending_decision = Some(PendingDecision {
        player_id: player_id.to_string(),
        kind,
        prompt,
        continuation: Continuation::after(AnswerContinuation::Extended(ExtendedAnswer::Cast {
            request: Box::new(request),
            choice,
        })),
    });
}

#[cfg(test)]
mod tests_offered_modes;
