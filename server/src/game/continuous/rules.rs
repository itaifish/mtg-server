use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::Duration;
use crate::game::ability::StaticAbility;
use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::effect::extended::ObjectEpoch;
use crate::game::effect::ControllerFilter;
use crate::game::event::TriggerPlayerRef;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

pub const CANT_CAST_SPELLS: &str = "an effect says you can't cast spells now";
pub const SPELL_LIMIT_REACHED: &str = "you can't cast another spell this turn";
pub const CANT_CAST_FROM_ZONE: &str = "an effect says spells can't be cast from that zone";

/// CR 604.1: a static ability that changes what players can do, instead of
/// the characteristics of objects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleAbility {
    /// CR 101.2: "can't" beats "can". `who` is relative to the controller
    /// of the source.
    CantCastSpells {
        who: TriggerPlayerRef,
        window: CastWindow,
    },
    /// "Each player can't cast more than N spells each turn."
    MaxSpellsPerTurn(u32),
    /// CR 601.2f
    SpellsCostMore {
        spells: SpellFilter,
        amount: u32,
    },
    /// CR 601.2f: reduces only the generic part of a cost.
    SpellsCostLess {
        spells: SpellFilter,
        amount: u32,
    },
    /// CR 601.2f: "each spell that would cost less than N mana to cast
    /// costs N mana to cast". It applies after every other change.
    SpellCostFloor {
        minimum: u32,
        while_untapped: bool,
    },
    CantCastFrom(Vec<ZoneType>),
    /// "Creatures entering don't cause abilities to trigger."
    CreaturesEnteringDontTrigger,
}

impl From<RuleAbility> for StaticAbility {
    fn from(ability: RuleAbility) -> Self {
        Self::Rule(ability)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CastWindow {
    Always,
    /// During the turn of the controller of the source.
    DuringYourTurn,
}

/// The spells that a cost change applies to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellFilter {
    /// The caster, relative to the controller of the source.
    pub controller: ControllerFilter,
    /// Empty matches every card type.
    pub card_types: Vec<CardType>,
    pub excluded_card_types: Vec<CardType>,
}

impl SpellFilter {
    pub fn any() -> Self {
        Self {
            controller: ControllerFilter::Any,
            card_types: vec![],
            excluded_card_types: vec![],
        }
    }

    fn matches(&self, spell_types: &[CardType], caster: &str, source_controller: &str) -> bool {
        let caster_matches = match self.controller {
            ControllerFilter::You => caster == source_controller,
            ControllerFilter::Opponent => caster != source_controller,
            ControllerFilter::Any => true,
        };
        let type_matches = self.card_types.is_empty()
            || self
                .card_types
                .iter()
                .any(|card_type| spell_types.contains(card_type));
        let excluded = self
            .excluded_card_types
            .iter()
            .any(|card_type| spell_types.contains(card_type));
        caster_matches && type_matches && !excluded
    }
}

/// CR 611.2: an effect of a resolved spell or ability that changes what
/// players can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuleEffect {
    pub kind: RuleEffectKind,
    pub duration: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RuleEffectKind {
    PlayerCantCastSpells(PlayerId),
    CreaturesCantAttack,
    /// The player may cast the card from exile.
    MayCast {
        object_id: ObjectId,
        player: PlayerId,
    },
    /// CR 614.1a: "If it would die, exile it instead."
    ExileInsteadOfDying(ObjectEpoch),
    /// CR 701.43a: the permanent does not untap during the next untap step
    /// of `controller`.
    Exerted {
        object: ObjectEpoch,
        controller: PlayerId,
    },
}

/// CR 601.2f: the changes that static abilities make to the cost of one
/// spell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CostChanges {
    pub increase: u32,
    pub reduction: u32,
    pub floor: Option<u32>,
}

impl GameState {
    pub fn add_rule_effect(&mut self, kind: RuleEffectKind, duration: Duration) {
        self.continuous_effects
            .rule_effects
            .push(RuleEffect { kind, duration });
    }

    fn rule_effects(&self) -> impl Iterator<Item = &RuleEffectKind> {
        self.continuous_effects
            .rule_effects
            .iter()
            .map(|effect| &effect.kind)
    }

    /// The rule-changing static abilities that function now, each with the
    /// permanent it is on. A permanent that lost its abilities has none
    /// (CR 613.1f).
    pub(crate) fn rule_abilities(&self) -> Vec<(ObjectId, RuleAbility)> {
        let is_rule = |ability: &StaticAbility| matches!(ability, StaticAbility::Rule(_));
        self.battlefield
            .iter()
            .filter(|source_id| {
                self.objects.get(source_id).is_some_and(|source| {
                    source
                        .definition
                        .abilities
                        .static_in(ZoneType::Battlefield)
                        .iter()
                        .any(is_rule)
                })
            })
            .filter_map(|source_id| Some((*source_id, self.effective_card(*source_id)?)))
            .flat_map(|(source_id, effective)| {
                effective
                    .abilities
                    .static_in(ZoneType::Battlefield)
                    .iter()
                    .filter_map(|ability| match ability {
                        StaticAbility::Rule(rule) => Some((source_id, rule.clone())),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    fn controller_of(&self, object_id: ObjectId) -> Option<&PlayerId> {
        self.objects.get(&object_id).map(|card| card.controller())
    }

    /// CR 101.2: why `player_id` cannot cast a spell from `from_zone` now,
    /// or `None` if no effect forbids it.
    pub fn cast_prohibition(&self, player_id: &str, from_zone: ZoneType) -> Option<&'static str> {
        let forbidden_by_effect = self.rule_effects().any(|kind| {
            matches!(kind, RuleEffectKind::PlayerCantCastSpells(player) if player == player_id)
        });
        if forbidden_by_effect {
            return Some(CANT_CAST_SPELLS);
        }

        let active_player = self.active_player().id.as_str();
        for (source_id, rule) in self.rule_abilities() {
            let Some(source_controller) = self.controller_of(source_id) else {
                continue;
            };
            match rule {
                RuleAbility::CantCastSpells { who, window } => {
                    let player_matches = match who {
                        TriggerPlayerRef::You => player_id == source_controller,
                        TriggerPlayerRef::Opponent => player_id != source_controller,
                        TriggerPlayerRef::Any => true,
                    };
                    let in_window = match window {
                        CastWindow::Always => true,
                        CastWindow::DuringYourTurn => active_player == source_controller,
                    };
                    if player_matches && in_window {
                        return Some(CANT_CAST_SPELLS);
                    }
                }
                RuleAbility::MaxSpellsPerTurn(limit) => {
                    if self.spells_cast_this_turn(player_id) >= limit {
                        return Some(SPELL_LIMIT_REACHED);
                    }
                }
                RuleAbility::CantCastFrom(zones) => {
                    if zones.contains(&from_zone) {
                        return Some(CANT_CAST_FROM_ZONE);
                    }
                }
                RuleAbility::SpellsCostMore { .. }
                | RuleAbility::SpellsCostLess { .. }
                | RuleAbility::SpellCostFloor { .. }
                | RuleAbility::CreaturesEnteringDontTrigger => {}
            }
        }
        None
    }

    /// CR 601.2f: the cost changes from static abilities for a spell with
    /// `spell_types` that `caster` casts.
    pub fn spell_cost_changes(&self, caster: &str, spell_types: &[CardType]) -> CostChanges {
        let mut changes = CostChanges::default();
        for (source_id, rule) in self.rule_abilities() {
            let Some(source) = self.objects.get(&source_id) else {
                continue;
            };
            match rule {
                RuleAbility::SpellsCostMore { spells, amount } => {
                    if spells.matches(spell_types, caster, source.controller()) {
                        changes.increase += amount;
                    }
                }
                RuleAbility::SpellsCostLess { spells, amount } => {
                    if spells.matches(spell_types, caster, source.controller()) {
                        changes.reduction += amount;
                    }
                }
                RuleAbility::SpellCostFloor {
                    minimum,
                    while_untapped,
                } => {
                    if !(while_untapped && source.tapped) {
                        changes.floor = Some(changes.floor.unwrap_or(0).max(minimum));
                    }
                }
                RuleAbility::CantCastSpells { .. }
                | RuleAbility::MaxSpellsPerTurn(_)
                | RuleAbility::CantCastFrom(_)
                | RuleAbility::CreaturesEnteringDontTrigger => {}
            }
        }
        changes
    }

    /// Whether an effect lets `player_id` cast the card `object_id` from
    /// exile.
    pub fn may_cast_from_exile(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.exile.contains(&object_id)
            && self.rule_effects().any(|kind| {
                matches!(
                    kind,
                    RuleEffectKind::MayCast { object_id: permitted, player }
                        if *permitted == object_id && player == player_id
                )
            })
    }

    pub fn creatures_cant_attack(&self) -> bool {
        self.rule_effects()
            .any(|kind| matches!(kind, RuleEffectKind::CreaturesCantAttack))
    }

    pub(crate) fn creature_entries_dont_trigger(&self) -> bool {
        self.rule_abilities()
            .iter()
            .any(|(_, rule)| matches!(rule, RuleAbility::CreaturesEnteringDontTrigger))
    }

    pub(crate) fn is_at_epoch(&self, object: &ObjectEpoch) -> bool {
        self.battlefield.contains(&object.object_id)
            && self
                .objects
                .get(&object.object_id)
                .is_some_and(|card| card.zone_timestamp == object.zone_timestamp)
    }

    pub(crate) fn object_epoch(&self, object_id: ObjectId) -> Option<ObjectEpoch> {
        let card = self.objects.get(&object_id)?;
        Some(ObjectEpoch {
            object_id,
            zone_timestamp: card.zone_timestamp,
        })
    }

    pub(crate) fn is_exiled_instead_of_dying(&self, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::ExileInsteadOfDying(object)
                    if object.object_id == object_id && self.is_at_epoch(object)
            )
        })
    }

    /// CR 701.43a: exerts a permanent. It does not untap during the next
    /// untap step of its controller.
    pub fn exert(&mut self, object_id: ObjectId) {
        let Some(object) = self.object_epoch(object_id) else {
            return;
        };
        let Some(controller) = self.controller_of(object_id).cloned() else {
            return;
        };
        self.add_rule_effect(
            RuleEffectKind::Exerted { object, controller },
            Duration::Indefinite,
        );
    }

    #[cfg(test)]
    pub(crate) fn is_exerted(&self, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::Exerted { object, .. }
                    if object.object_id == object_id && self.is_at_epoch(object)
            )
        })
    }

    /// CR 701.43a, 502.3: the permanents that stay tapped in the untap step
    /// of `controller`. The exertion is used up.
    pub(crate) fn take_exerted(&mut self, controller: &str) -> BTreeSet<ObjectId> {
        let exerted: BTreeSet<ObjectId> = self
            .rule_effects()
            .filter_map(|kind| match kind {
                RuleEffectKind::Exerted {
                    object,
                    controller: player,
                } if player == controller && self.is_at_epoch(object) => Some(object.object_id),
                _ => None,
            })
            .collect();
        self.continuous_effects.rule_effects.retain(|effect| {
            !matches!(
                &effect.kind,
                RuleEffectKind::Exerted { controller: player, .. } if player == controller
            )
        });
        exerted
    }
}
