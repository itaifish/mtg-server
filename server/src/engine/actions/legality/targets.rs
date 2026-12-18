use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::effect::extended::{ExtendedFilter, ExtendedTargetKind, TargetController};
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

/// CR 601.2c: the targets chosen with the one that is checked.
#[derive(Clone, Copy)]
enum Chosen<'a> {
    /// A relation to another target is not checked.
    Unknown,
    All(&'a [SpellTarget]),
    Each(&'a [Option<SpellTarget>]),
}

impl<'a> Chosen<'a> {
    fn at(self, index: usize) -> Option<&'a SpellTarget> {
        match self {
            Self::Unknown => None,
            Self::All(targets) => targets.get(index),
            Self::Each(targets) => targets.get(index).and_then(Option::as_ref),
        }
    }
}

/// The spell or ability whose target is checked.
#[derive(Clone, Copy)]
struct Targeting<'a> {
    state: &'a GameState,
    controller: &'a str,
    /// CR 702.16b: the source, so protection can be checked.
    source_id: Option<ObjectId>,
    chosen: Chosen<'a>,
}

/// CR 601.2c: one legal target for each requirement, in order, with the source of the spell or ability
/// so protection can be checked (CR 702.16b). CR 115.1: a target that
/// "that player controls" is checked against the target it names.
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
    let targeting = Targeting {
        state,
        controller,
        source_id,
        chosen: Chosen::All(targets),
    };
    let all_legal = requirements
        .iter()
        .zip(targets)
        .all(|(kinds, target)| targeting.allows(kinds, target));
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
/// by a spell or ability of that color. A relation to another target of
/// the spell or ability is not checked.
pub(crate) fn is_legal_target_from(
    state: &GameState,
    controller: &str,
    source_id: Option<ObjectId>,
    kinds: &[TargetKind],
    target: &SpellTarget,
) -> bool {
    let targeting = Targeting {
        state,
        controller,
        source_id,
        chosen: Chosen::Unknown,
    };
    targeting.allows(kinds, target)
}

/// CR 601.2c, 115.1: `is_legal_target_from` for a target whose kinds can
/// name the targets in `chosen`, which holds the target of each
/// requirement that has one.
pub(super) fn is_legal_target_among(
    state: &GameState,
    (controller, source_id): (&str, Option<ObjectId>),
    kinds: &[TargetKind],
    target: &SpellTarget,
    chosen: &[Option<SpellTarget>],
) -> bool {
    let targeting = Targeting {
        state,
        controller,
        source_id,
        chosen: Chosen::Each(chosen),
    };
    targeting.allows(kinds, target)
}

impl Targeting<'_> {
    fn allows(self, kinds: &[TargetKind], target: &SpellTarget) -> bool {
        kinds.iter().any(|kind| self.is_kind(target, kind))
    }

    fn is_kind(self, target: &SpellTarget, kind: &TargetKind) -> bool {
        let Self {
            state,
            controller,
            source_id,
            ..
        } = self;
        match (kind, target) {
            (TargetKind::Player, SpellTarget::Player(player_id)) => {
                state.living_turn_order.contains(player_id)
                    && !state.has_hexproof_from_source(player_id, controller, source_id)
            }
            (
                TargetKind::Extended(ExtendedTargetKind::Opponent),
                SpellTarget::Player(player_id),
            ) => {
                state.living_turn_order.contains(player_id)
                    && player_id != controller
                    && !state.has_hexproof_from_source(player_id, controller, source_id)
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
                self.is_kind(target, kind)
                    && match target {
                        SpellTarget::Object(object_id) => {
                            let target_controller = state
                                .objects
                                .get(object_id)
                                .map(|card| card.controller().as_str());
                            controller_matches(controlled_by, target_controller, controller)
                                && object_matches_filters_from(
                                    state, *object_id, filters, source_id,
                                )
                        }
                        SpellTarget::Player(player_id) => {
                            controller_matches(controlled_by, Some(player_id), controller)
                        }
                    }
            }
            (TargetKind::Extended(ExtendedTargetKind::ControlledBy { kind, player }), target) => {
                self.is_kind(target, kind) && self.is_controlled_by(target, player)
            }
            (_, SpellTarget::Player(_)) => false,
            (kind, SpellTarget::Object(object_id)) => self.object_is_kind(*object_id, kind),
        }
    }

    /// CR 115.1: "that player controls". A target that names a target not
    /// chosen yet passes.
    fn is_controlled_by(self, target: &SpellTarget, player: &TargetController) -> bool {
        let SpellTarget::Object(object_id) = target else {
            return false;
        };
        let required = match player {
            TargetController::Bound(player_id) => Some(player_id.clone()),
            TargetController::EventPlayer => None,
            TargetController::OfTarget(index) => match self.chosen.at(*index) {
                Some(earlier) => target_player(self.state, earlier),
                None => return true,
            },
        };
        let actual = self
            .state
            .objects
            .get(object_id)
            .map(|card| card.controller());
        required.is_some() && actual == required.as_ref()
    }

    fn object_is_kind(self, object_id: ObjectId, kind: &TargetKind) -> bool {
        let Self {
            state,
            controller,
            source_id,
            ..
        } = self;
        match kind {
            TargetKind::Player | TargetKind::Extended(ExtendedTargetKind::Opponent) => false,
            TargetKind::Spell => state.stack.contains(&object_id),
            TargetKind::Permanent => {
                is_targetable_permanent(state, controller, source_id, object_id)
            }
            TargetKind::Extended(ExtendedTargetKind::CardInGraveyard) => {
                matches!(state.find_zone(object_id), Some((ZoneType::Graveyard, _)))
            }
            TargetKind::Extended(
                ExtendedTargetKind::Restricted { .. } | ExtendedTargetKind::ControlledBy { .. },
            ) => self.is_kind(&SpellTarget::Object(object_id), kind),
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
}

/// "That player or that planeswalker's controller": the player who is the
/// target, or the controller of the permanent that is.
fn target_player(state: &GameState, target: &SpellTarget) -> Option<PlayerId> {
    match target {
        SpellTarget::Player(player_id) => Some(player_id.clone()),
        SpellTarget::Object(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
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
    hexproof_ok
        && !protected_from_source(state, source_id, object_id)
        && !state.permanent_has_hexproof_from_source(object_id, controller, source_id)
}

fn protected_from_source(
    state: &GameState,
    source_id: Option<ObjectId>,
    object_id: ObjectId,
) -> bool {
    let Some(source_id) = source_id else {
        return false;
    };
    state.is_protected_from(object_id, source_id)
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
