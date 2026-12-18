use crate::game::card::{CardDefinition, CardType, ObjectId};
use crate::game::continuous::Duration;
use crate::game::event::TriggerPlayerRef;
use crate::game::mana::Color;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

use super::{
    chosen_name, controller_matches, CastWindow, CostChanges, PonzaRule, RuleAbility,
    RuleEffectKind, SpellFilter, ACTIVATED_ABILITIES_CANT_BE_ACTIVATED, CANT_CAST_FROM_ZONE,
    CANT_CAST_SPELLS, SPELL_LIMIT_REACHED,
};

impl GameState {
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
                RuleAbility::Ponza(PonzaRule::OpponentsCastOnlyFromHand) => {
                    if player_id != source_controller && from_zone != ZoneType::Hand {
                        return Some(CANT_CAST_FROM_ZONE);
                    }
                }
                RuleAbility::SpellsCostMore { .. }
                | RuleAbility::SpellsCostLess { .. }
                | RuleAbility::SpellCostFloor { .. }
                | RuleAbility::CantActivateAbilities { .. }
                | RuleAbility::CantActivateNamedAbilities { .. }
                | RuleAbility::NamedSpellsCostMore { .. }
                | RuleAbility::CantEnterFrom { .. }
                | RuleAbility::CantAttackIfPowerGreaterThanControllersHand
                | RuleAbility::CreaturesEnteringDontTrigger
                | RuleAbility::LandManaBecomesOneColorless
                | RuleAbility::SpellsCostMorePerSpellThisTurn { .. }
                | RuleAbility::Control(_)
                | RuleAbility::AtClassLevel { .. }
                | RuleAbility::NoncombatDamageBonus { .. }
                | RuleAbility::DrawsExtraWithSmallHand { .. }
                | RuleAbility::Ramp(_)
                | RuleAbility::Ponza(_) => {}
            }
        }
        None
    }

    /// CR 601.2f: the cost changes from static abilities for a spell with
    /// `spell_types` that `caster` casts.
    #[cfg(test)]
    pub fn spell_cost_changes(&self, caster: &str, spell_types: &[CardType]) -> CostChanges {
        self.spell_cost_changes_with_colors(caster, spell_types, &[], None)
    }

    fn spell_cost_changes_with_colors(
        &self,
        caster: &str,
        spell_types: &[CardType],
        spell_colors: &[Color],
        mana_value: Option<u32>,
    ) -> CostChanges {
        let mut changes = CostChanges::default();
        let color_matches =
            |spells: &SpellFilter| spells.matches_qualities(spell_colors, mana_value);
        for kind in self.rule_effects() {
            if let RuleEffectKind::SpellsCostLess {
                player,
                card_types,
                amount,
            } = kind
            {
                let type_matches = card_types
                    .iter()
                    .any(|card_type| spell_types.contains(card_type));
                if player == caster && type_matches {
                    changes.reduction += amount;
                }
            }
        }
        for (source_id, rule) in self.rule_abilities() {
            let Some(source) = self.objects.get(&source_id) else {
                continue;
            };
            match rule {
                RuleAbility::SpellsCostMore { spells, amount } => {
                    if spells.matches(spell_types, caster, source.controller())
                        && color_matches(&spells)
                    {
                        changes.increase += amount;
                    }
                }
                RuleAbility::SpellsCostLess { spells, amount } => {
                    if spells.matches(spell_types, caster, source.controller())
                        && color_matches(&spells)
                    {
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
                RuleAbility::SpellsCostMorePerSpellThisTurn { amount } => {
                    changes.increase += amount.saturating_mul(self.spells_cast_this_turn(caster));
                }
                RuleAbility::CantCastSpells { .. }
                | RuleAbility::MaxSpellsPerTurn(_)
                | RuleAbility::LandManaBecomesOneColorless
                | RuleAbility::CantCastFrom(_)
                | RuleAbility::CantActivateAbilities { .. }
                | RuleAbility::CantActivateNamedAbilities { .. }
                | RuleAbility::NamedSpellsCostMore { .. }
                | RuleAbility::CantEnterFrom { .. }
                | RuleAbility::CantAttackIfPowerGreaterThanControllersHand
                | RuleAbility::CreaturesEnteringDontTrigger
                | RuleAbility::Control(_)
                | RuleAbility::AtClassLevel { .. }
                | RuleAbility::NoncombatDamageBonus { .. }
                | RuleAbility::DrawsExtraWithSmallHand { .. }
                | RuleAbility::Ramp(_)
                | RuleAbility::Ponza(_) => {}
            }
        }
        changes
    }

    /// CR 601.2f: the cost changes for one named spell. The generic
    /// `spell_cost_changes` cannot see the name.
    pub fn spell_cost_changes_for_card(
        &self,
        caster: &str,
        definition: &CardDefinition,
    ) -> CostChanges {
        let mana_value = definition
            .mana_cost
            .as_ref()
            .map_or(0, |mana_cost| mana_cost.mana_value());
        let mut changes = self.spell_cost_changes_with_colors(
            caster,
            &definition.card_types,
            &definition.colors,
            Some(mana_value),
        );
        for (source_id, rule) in self.rule_abilities() {
            let RuleAbility::NamedSpellsCostMore { amount } = rule else {
                continue;
            };
            let matches_name = self
                .objects
                .get(&source_id)
                .and_then(chosen_name)
                .is_some_and(|name| name.eq_ignore_ascii_case(&definition.name));
            if matches_name {
                changes.increase += amount;
            }
        }
        changes
    }

    /// CR 602.5: why an activated ability cannot be activated now, or
    /// `None`. `is_mana_ability` is true for the no-stack mana path.
    pub fn activated_ability_prohibited(
        &self,
        player_id: &str,
        source_id: ObjectId,
        is_mana_ability: bool,
    ) -> Option<&'static str> {
        let source = self.objects.get(&source_id)?;
        let effective = self.effective_card(source_id)?;
        for (rule_source_id, rule) in self.rule_abilities() {
            let rule_source = self.objects.get(&rule_source_id)?;
            let rule_controller = rule_source.controller();
            let blocked = match &rule {
                RuleAbility::CantActivateAbilities {
                    controller,
                    card_types,
                    except_mana_abilities,
                } => {
                    // CR 109.2: "artifacts" and "creatures" mean permanents,
                    // so a card in a hand can still cycle.
                    self.battlefield.contains(&source_id)
                        && controller_matches(controller, source.controller(), rule_controller)
                        && card_types
                            .iter()
                            .all(|card_type| effective.card_types.contains(card_type))
                        && !(*except_mana_abilities && is_mana_ability)
                }
                RuleAbility::CantActivateNamedAbilities {
                    except_mana_abilities,
                } => {
                    let same_name = chosen_name(rule_source)
                        .is_some_and(|name| name.eq_ignore_ascii_case(&source.definition.name));
                    same_name && !(*except_mana_abilities && is_mana_ability)
                }
                _ => false,
            };
            if blocked {
                return Some(ACTIVATED_ABILITIES_CANT_BE_ACTIVATED);
            }
        }
        let _ = player_id;
        None
    }

    /// Whether an effect lets `player_id` cast the card `object_id` from
    /// exile.
    pub fn may_cast_from_exile(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.exile.contains(&object_id)
            && self.rule_effects().any(|kind| match kind {
                RuleEffectKind::MayCast { object, player } => {
                    object.object_id == object_id
                        && player == player_id
                        && self.is_same_stay(object)
                }
                RuleEffectKind::MayPlay { object, player } => {
                    object.object_id == object_id
                        && player == player_id
                        && self.is_same_stay(object)
                }
                RuleEffectKind::MayCastFree { object, player, .. } => {
                    object.object_id == object_id
                        && player == player_id
                        && self.is_same_stay(object)
                }
                RuleEffectKind::MayCastWarped {
                    object,
                    player,
                    exiled_turn,
                }
                | RuleEffectKind::MayCastPlotted {
                    object,
                    player,
                    exiled_turn,
                } => {
                    object.object_id == object_id
                        && player == player_id
                        && self.turn_number > *exiled_turn
                        && self.is_same_stay(object)
                }
                _ => false,
            })
    }

    /// Takes back the permission to cast the exiled card without paying
    /// its mana cost, after a cast that did not happen.
    pub(crate) fn revoke_free_cast(&mut self, object_id: ObjectId) {
        self.continuous_effects.rule_effects.retain(|effect| {
            !matches!(
                &effect.kind,
                RuleEffectKind::MayCastFree { object, .. } if object.object_id == object_id
            )
        });
    }

    pub fn may_cast_free_from_exile(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.exile.contains(&object_id)
            && (self.may_cast_plotted(player_id, object_id)
                || self.rule_effects().any(|kind| {
                    matches!(
                        kind,
                        RuleEffectKind::MayCastFree { object, player, .. }
                            if object.object_id == object_id
                                && player == player_id
                                && self.is_same_stay(object)
                    )
                }))
    }

    /// CR 702.85a: the mana value that a spell cast from exile without
    /// paying its mana cost must be less than. `None` when a permission
    /// that allows the cast has no such limit, since that one can be used.
    pub fn free_cast_mana_value_below(&self, player_id: &str, object_id: ObjectId) -> Option<u32> {
        if !self.exile.contains(&object_id) {
            return None;
        }
        let limits: Vec<Option<u32>> = self
            .rule_effects()
            .filter_map(|kind| match kind {
                RuleEffectKind::MayCastFree {
                    object,
                    player,
                    mana_value_below,
                } if object.object_id == object_id
                    && player == player_id
                    && self.is_same_stay(object) =>
                {
                    Some(*mana_value_below)
                }
                _ => None,
            })
            .collect();
        if limits.contains(&None) || self.may_cast_plotted(player_id, object_id) {
            return None;
        }
        limits.into_iter().flatten().max()
    }

    /// CR 702.170d: the card is plotted and `player_id` may cast it now.
    pub fn may_cast_plotted(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::MayCastPlotted { object, player, exiled_turn }
                    if object.object_id == object_id
                        && player == player_id
                        && self.turn_number > *exiled_turn
                        && self.is_same_stay(object)
            )
        })
    }

    /// CR 702.170a: whether the card in exile is plotted.
    pub fn is_plotted(&self, object_id: ObjectId) -> bool {
        self.rule_effects().any(|kind| {
            matches!(
                kind,
                RuleEffectKind::MayCastPlotted { object, .. }
                    if object.object_id == object_id && self.is_same_stay(object)
            )
        })
    }

    /// CR 305.1: an effect lets `player_id` play the exiled card, which
    /// covers playing it as a land.
    pub fn may_play_from_exile(&self, player_id: &str, object_id: ObjectId) -> bool {
        self.exile.contains(&object_id)
            && self.rule_effects().any(|kind| {
                matches!(
                    kind,
                    RuleEffectKind::MayPlay { object, player }
                        if object.object_id == object_id
                            && player == player_id
                            && self.is_same_stay(object)
                )
            })
    }

    /// CR 702.170a: exiles the card from its owner's hand and plots it.
    pub(crate) fn plot(&mut self, object_id: ObjectId) {
        if !self.exile.contains(&object_id) {
            return;
        }
        let (Some(object), Some(owner)) = (
            self.object_epoch(object_id),
            self.objects.get(&object_id).map(|card| card.owner.clone()),
        ) else {
            return;
        };
        self.add_rule_effect(
            RuleEffectKind::MayCastPlotted {
                object,
                player: owner,
                exiled_turn: self.turn_number,
            },
            Duration::Indefinite,
        );
    }
}
