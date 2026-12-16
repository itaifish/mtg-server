use crate::game::card::{CardType, ObjectId};
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind};
use crate::game::effect::{ControllerFilter, Filter, TargetKind};
use crate::game::event::object_matches_filters_from;
use crate::game::keyword::Keyword;
use crate::game::stack::{SpellTarget, StackEntryKind};
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::super::ActionError;
use super::{illegal, ILLEGAL_TARGET};

/// The filter that makes a restricted target kind a triggered ability.
const TRIGGERED_ABILITY: Filter = Filter::Extended(ExtendedFilter::TriggeredAbility);

/// The card type that a permanent needs to be a target of each kind.
const PERMANENT_TARGET_TYPES: [(TargetKind, CardType); 6] = [
    (TargetKind::Creature, CardType::Creature),
    (TargetKind::Planeswalker, CardType::Planeswalker),
    (TargetKind::Battle, CardType::Battle),
    (TargetKind::Artifact, CardType::Artifact),
    (TargetKind::Enchantment, CardType::Enchantment),
    (TargetKind::Land, CardType::Land),
];

/// CR 601.2c: one legal target for each requirement, in order, with the source of the spell or ability
/// so protection can be checked (CR 702.16b).
pub(crate) fn check_targets_from(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    requirements: &[Vec<TargetKind>],
    targets: &[SpellTarget],
) -> Result<(), ActionError> {
    if targets.len() != requirements.len() {
        return Err(ActionError::Illegal(format!(
            "{} target(s) required, got {}",
            requirements.len(),
            targets.len()
        )));
    }
    let all_legal = requirements
        .iter()
        .zip(targets)
        .all(|(kinds, target)| is_legal_target_from(state, controller, source_id, kinds, target));
    if !all_legal {
        return Err(illegal(ILLEGAL_TARGET));
    }
    Ok(())
}

/// CR 115.1: whether a spell or ability that `controller` controls can
/// target `target` as one of `kinds`. A permanent is read after continuous
/// effects (CR 613).
#[cfg(test)]
pub(crate) fn is_legal_target(
    state: &GameState,
    controller: &str,
    kinds: &[TargetKind],
    target: &SpellTarget,
) -> bool {
    is_legal_target_from(state, controller, None, kinds, target)
}

/// CR 702.16b: a permanent with protection from a color can't be targeted
/// by a spell or ability of that color.
pub(crate) fn is_legal_target_from(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    kinds: &[TargetKind],
    target: &SpellTarget,
) -> bool {
    kinds
        .iter()
        .any(|kind| target_is_kind(state, controller, source_id, target, kind))
}

fn target_is_kind(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    target: &SpellTarget,
    kind: &TargetKind,
) -> bool {
    match (kind, target) {
        (TargetKind::Player, SpellTarget::Player(player_id)) => {
            state.living_turn_order.contains(player_id)
        }
        (TargetKind::Extended(ExtendedTargetKind::Opponent), SpellTarget::Player(player_id)) => {
            state.living_turn_order.contains(player_id) && player_id != controller
        }
        (
            TargetKind::Extended(ExtendedTargetKind::Restricted {
                controller: controlled_by,
                filters,
                ..
            }),
            target,
        ) if filters.contains(&TRIGGERED_ABILITY) => {
            is_triggered_ability(state, controlled_by, controller, target)
        }
        (
            TargetKind::Extended(ExtendedTargetKind::Restricted {
                kind,
                controller: controlled_by,
                filters,
            }),
            target,
        ) => {
            target_is_kind(state, controller, source_id, target, kind)
                && match target {
                    SpellTarget::Object(object_id) => {
                        let target_controller = state
                            .objects
                            .get(object_id)
                            .map(|card| card.controller().as_str());
                        controller_matches(controlled_by, target_controller, controller)
                            && object_matches_filters_from(state, *object_id, filters, source_id)
                    }
                    SpellTarget::Player(player_id) => {
                        controller_matches(controlled_by, Some(player_id), controller)
                    }
                }
        }
        (_, SpellTarget::Player(_)) => false,
        (kind, SpellTarget::Object(object_id)) => {
            object_is_kind(state, controller, source_id, *object_id, kind)
        }
    }
}

/// CR 113.7, 115.1: the target is a triggered ability on the stack whose
/// controller matches.
fn is_triggered_ability(
    state: &GameState,
    controlled_by: &ControllerFilter,
    you: &str,
    target: &SpellTarget,
) -> bool {
    let SpellTarget::Object(entry_id) = target else {
        return false;
    };
    state.stack.entry(*entry_id).is_some_and(|entry| {
        matches!(
            entry.kind,
            StackEntryKind::Ability {
                triggered: true,
                ..
            }
        ) && controller_matches(controlled_by, Some(&entry.controller), you)
    })
}

fn controller_matches(filter: &ControllerFilter, player: Option<&str>, you: &str) -> bool {
    match filter {
        ControllerFilter::You => player == Some(you),
        ControllerFilter::Opponent => player.is_some_and(|player| player != you),
        ControllerFilter::Any => true,
    }
}

fn object_is_kind(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    object_id: ObjectId,
    kind: &TargetKind,
) -> bool {
    match kind {
        TargetKind::Player | TargetKind::Extended(ExtendedTargetKind::Opponent) => false,
        TargetKind::Spell => state.stack.contains(&object_id),
        TargetKind::Permanent => is_targetable_permanent(state, controller, source_id, object_id),
        TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => {
            matches!(state.find_zone(object_id), Some((ZoneType::Graveyard, _)))
        }
        TargetKind::Extended(ExtendedTargetKind::Restricted { .. }) => target_is_kind(
            state,
            controller,
            source_id,
            &SpellTarget::Object(object_id),
            kind,
        ),
        typed => {
            is_targetable_permanent(state, controller, source_id, object_id)
                && state.effective_card(object_id).is_some_and(|effective| {
                    PERMANENT_TARGET_TYPES
                        .iter()
                        .any(|(target_kind, card_type)| {
                            target_kind == typed && effective.card_types.contains(card_type)
                        })
                })
        }
    }
}

/// CR 702.11b: a permanent with hexproof cannot be the target of a spell or
/// ability that an opponent controls.
/// CR 702.16b: a permanent with protection from a color can't be targeted
/// by a spell or ability of that color.
fn is_targetable_permanent(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    object_id: ObjectId,
) -> bool {
    if !state.battlefield.contains(&object_id) {
        return false;
    }
    let Some(card) = state.objects.get(&object_id) else {
        return false;
    };
    let hexproof_ok = card.controller() == controller
        || !state.has_effective_keyword(object_id, &Keyword::Hexproof);
    hexproof_ok && !protected_from_source(state, source_id, object_id)
}

fn protected_from_source(
    state: &GameState,
    source_id: Option<ObjectId>,
    object_id: ObjectId,
) -> bool {
    let Some(source_id) = source_id else {
        return false;
    };
    let Some(source) = state.effective_card(source_id) else {
        return false;
    };
    let Some(target) = state.effective_card(object_id) else {
        return false;
    };
    target.keywords.keys().any(|keyword| {
        let Keyword::Protection(quality) = keyword else {
            return false;
        };
        source
            .colors
            .iter()
            .any(|color| color.name() == quality.as_str())
    })
}

/// Every player, permanent, spell, and card in a graveyard that `controller`
/// can target as one of `kinds`, in turn order and then in object order.
pub(crate) fn legal_targets(
    state: &GameState,
    controller: &str,
    kinds: &[TargetKind],
) -> Vec<SpellTarget> {
    legal_targets_from(state, controller, None, kinds)
}

/// CR 702.16b: as `legal_targets`, with the source of the spell or ability
/// so protection is applied.
pub(crate) fn legal_targets_from(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    kinds: &[TargetKind],
) -> Vec<SpellTarget> {
    let players = state
        .living_turn_order
        .iter()
        .cloned()
        .map(SpellTarget::Player);
    let permanents = state.battlefield.iter().copied().map(SpellTarget::Object);
    let spells_and_triggered_abilities =
        state
            .stack
            .entries()
            .iter()
            .filter_map(|entry| match entry.kind {
                StackEntryKind::Spell { object_id } => Some(SpellTarget::Object(object_id)),
                StackEntryKind::Ability {
                    triggered: true, ..
                } => Some(SpellTarget::Object(entry.id)),
                StackEntryKind::Ability { .. } => None,
            });
    let graveyard_cards = state
        .player_zones
        .values()
        .flat_map(|zones| zones.graveyard.iter().copied())
        .map(SpellTarget::Object);
    players
        .chain(permanents)
        .chain(spells_and_triggered_abilities)
        .chain(graveyard_cards)
        .filter(|target| is_legal_target_from(state, controller, source_id, kinds, target))
        .collect()
}
