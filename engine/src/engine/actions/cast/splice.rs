use std::ops::ControlFlow;
use std::slice;

use crate::game::card::{CardDefinition, ObjectId};
use crate::game::casting::{CastRequest, Splice};
use crate::game::effect::extended::shift_target_indices;
use crate::game::effect::{target_requirements, Effect};
use crate::game::mana::ManaCost;
use crate::game::state::GameState;

use super::super::legality::illegal;
use super::super::ActionError;
use super::ask::ask_splice;
use super::cost::automatic_payment;
use super::payment::{total_from_pool, GenericOff};
use super::resolution_mana::{can_pay_within, Reach};
use super::Step;

pub(crate) const INVALID_SPLICE: &str =
    "each spliced card is a different card in your hand that splices onto this spell";
/// CR 702.47a: the payment check runs with no X announced yet.
const NO_X: u32 = 0;
/// The most candidates whose combinations are checked for a payment. A
/// hand holds more splice cards than this only in a test of the bound.
const MAX_CHECKED_CANDIDATES: usize = 12;

/// CR 702.47a: the cards in the caster's hand that can be spliced onto the
/// spell being cast. CR 702.47b: a card whose effect needs targets can't be
/// spliced onto a modal spell, which collects its targets mode by mode.
pub(crate) fn splice_candidates(
    state: &GameState,
    player_id: &str,
    spell: ObjectId,
    definition: &CardDefinition,
) -> Vec<ObjectId> {
    let Some(zones) = state.player_zones.get(player_id) else {
        return vec![];
    };
    let modal = definition.casting.modes.is_some();
    zones
        .hand
        .iter()
        .copied()
        .filter(|card| *card != spell)
        .filter(|card| {
            state.objects.get(card).is_some_and(|candidate| {
                let splices = splice_of(&candidate.definition)
                    .is_some_and(|splice| definition.subtypes.contains(&splice.onto_subtype));
                let targets = candidate
                    .definition
                    .spell_effect
                    .as_ref()
                    .is_some_and(|effect| !target_requirements(effect).is_empty());
                splices && candidate.definition.spell_effect.is_some() && !(modal && targets)
            })
        })
        .collect()
}

fn splice_of(definition: &CardDefinition) -> Option<&Splice> {
    definition.casting.splice.as_ref()
}

/// CR 702.47a, 601.2b: the cards the caster splices onto the spell, from
/// the cast or from a decision. The decision offers only as many cards as
/// the caster can pay the splice costs of, so every answer in its bounds
/// can be paid.
pub(super) fn choose_splice(
    state: &mut GameState,
    player_id: &str,
    request: &CastRequest,
    definition: &CardDefinition,
    base: &ManaCost,
) -> Step<Vec<ObjectId>> {
    let candidates = splice_candidates(state, player_id, request.object_id, definition);
    if let Some(chosen) = &request.spliced {
        check_spliced(chosen, &candidates)?;
        return Ok(ControlFlow::Continue(chosen.clone()));
    }
    let (offered, most) = payable_splices(state, player_id, request, definition, base, &candidates);
    if most == 0 {
        return Ok(ControlFlow::Continue(vec![]));
    }
    ask_splice(state, player_id, request.clone(), &offered, most);
    Ok(ControlFlow::Break(()))
}

/// CR 702.47b: a card is spliced onto the same spell at most once.
fn check_spliced(chosen: &[ObjectId], candidates: &[ObjectId]) -> Result<(), ActionError> {
    let valid = chosen
        .iter()
        .enumerate()
        .all(|(position, card)| candidates.contains(card) && !chosen[..position].contains(card));
    if !valid {
        return Err(illegal(INVALID_SPLICE));
    }
    Ok(())
}

/// The candidates whose splice cost alone can be paid with the spell, and
/// the size of the largest set of them whose splice costs can all be paid.
/// The payment of the cast refuses an answer whose costs together are too
/// much.
fn payable_splices(
    state: &GameState,
    player_id: &str,
    request: &CastRequest,
    definition: &CardDefinition,
    base: &ManaCost,
    candidates: &[ObjectId],
) -> (Vec<ObjectId>, u32) {
    let checked = &candidates[..candidates.len().min(MAX_CHECKED_CANDIDATES)];
    let purpose = state.spell_purpose(request.object_id);
    let payable = |subset: &[ObjectId]| {
        let mut cost = base.clone();
        add_splice_costs(state, &mut cost, subset);
        let total = total_from_pool(
            state,
            player_id,
            definition,
            &cost,
            NO_X,
            GenericOff::default(),
        );
        if request.in_resolution {
            return can_pay_within(state, player_id, &total, NO_X, &purpose, Reach::Automatic);
        }
        state.get_player(player_id).is_some_and(|player| {
            automatic_payment(&player.mana_pool, &total, NO_X, &purpose).is_ok()
        })
    };
    let offered: Vec<ObjectId> = checked
        .iter()
        .copied()
        .filter(|card| payable(slice::from_ref(card)))
        .collect();
    let most = (0u32..1 << offered.len())
        .filter(|mask| {
            let subset: Vec<ObjectId> = offered
                .iter()
                .enumerate()
                .filter(|(position, _)| mask & (1 << position) != 0)
                .map(|(_, card)| *card)
                .collect();
            payable(&subset)
        })
        .map(u32::count_ones)
        .max()
        .unwrap_or(0);
    (offered, most)
}

/// CR 702.47a, 601.2f: each splice cost is an additional cost of the
/// spell.
pub(super) fn add_splice_costs(state: &GameState, base: &mut ManaCost, spliced: &[ObjectId]) {
    for card in spliced {
        if let Some(splice) = state
            .objects
            .get(card)
            .and_then(|card| splice_of(&card.definition))
        {
            base.symbols.extend(splice.cost.symbols.iter().copied());
        }
    }
}

/// CR 702.47b, 702.47c: the spell follows its instructions first, then
/// those of each spliced card in the chosen order. CR 702.47d: the targets
/// of a spliced card follow the targets of the spell and of the cards
/// spliced before it.
pub(super) fn with_spliced_effects(
    state: &GameState,
    effect: Option<Effect>,
    spliced: &[ObjectId],
) -> Option<Effect> {
    if spliced.is_empty() {
        return effect;
    }
    let mut offset = effect
        .as_ref()
        .map_or(0, |effect| target_requirements(effect).len());
    let mut effects: Vec<Effect> = effect.into_iter().collect();
    for card in spliced {
        let Some(mut added) = state
            .objects
            .get(card)
            .and_then(|card| card.definition.spell_effect.clone())
        else {
            continue;
        };
        let added_targets = target_requirements(&added).len();
        shift_target_indices(&mut added, offset);
        offset += added_targets;
        effects.push(added);
    }
    Some(Effect::Sequence(effects))
}
