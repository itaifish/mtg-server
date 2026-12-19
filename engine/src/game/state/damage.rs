use crate::game::card::{CardType, ObjectId, PlayerId};
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::keyword::Keyword;
use crate::game::replacement::PendingDamage;

use super::GameState;

/// CR 702.15b: the life that damage from a source with lifelink makes its
/// controller gain.
pub(crate) struct LifelinkGain {
    pub(crate) controller: PlayerId,
    pub(crate) amount: u32,
}

impl GameState {
    /// CR 120.1a: damage can be dealt to a player in the game or to an
    /// object on the battlefield.
    pub(crate) fn can_receive_damage(&self, target: &DamageTarget) -> bool {
        match target {
            DamageTarget::Player(player_id) => self.has_player(player_id),
            DamageTarget::Object(object_id) => {
                self.battlefield.contains(object_id) && self.objects.contains_key(object_id)
            }
        }
    }

    /// CR 120: `source` deals `amount` damage to `target`. Damage to an
    /// object that is not on the battlefield, or to a player who is not in
    /// the game, is not dealt. Protection prevents the damage first
    /// (CR 702.16e). CR 616.1: the damage waits for the affected player to
    /// choose only when the order of the effects changes the result. A
    /// noncombat damage bonus (CR 614.1a) that applies before the shield
    /// of a chosen source (CR 615.8) raises the damage that the shield
    /// deals back. Infect (CR 702.90b) is not implemented.
    pub fn deal_damage(
        &mut self,
        source: ObjectId,
        target: DamageTarget,
        amount: u32,
        is_combat: bool,
    ) {
        if let Some(LifelinkGain { controller, amount }) =
            self.deal_damage_before_lifelink(source, target, amount, is_combat)
        {
            self.gain_life(&controller, amount);
        }
    }

    /// Deals the damage and returns the life its source's lifelink gains,
    /// which the caller gains in one event per source.
    pub(crate) fn deal_damage_before_lifelink(
        &mut self,
        source: ObjectId,
        target: DamageTarget,
        amount: u32,
        is_combat: bool,
    ) -> Option<LifelinkGain> {
        // CR 120.8
        if amount == 0 {
            return None;
        }
        if !self.can_receive_damage(&target) {
            return None;
        }
        if let DamageTarget::Object(object_id) = &target {
            if self.damage_is_prevented_by_protection(source, *object_id) {
                return None;
            }
        }
        let source_controller = self
            .objects
            .get(&source)
            .map(|card| card.controller().clone());
        self.deal_after_replacements(PendingDamage {
            source,
            dealt_as: self.damage_source_stay(source),
            source_controller,
            target,
            amount,
            is_combat,
            applied: vec![],
        })
    }

    /// CR 120.4b: deals the damage that its replacement effects left.
    pub(crate) fn deal_replaced_damage(&mut self, damage: PendingDamage) -> Option<LifelinkGain> {
        let PendingDamage {
            source,
            source_controller,
            target,
            amount,
            is_combat,
            ..
        } = damage;
        if let DamageTarget::Player(player_id) = &target {
            if !is_combat {
                self.turn_trackers
                    .record_noncombat_damage(player_id, amount);
            }
        }
        let source_effective = self.effective_card(source);
        let source_has_lifelink = source_effective
            .as_ref()
            .is_some_and(|card| card.has_keyword(&Keyword::Lifelink));
        let source_has_deathtouch = source_effective
            .as_ref()
            .is_some_and(|card| card.has_keyword(&Keyword::Deathtouch));

        // CR 120.4b: abilities that trigger on damage trigger before the
        // damage has its results.
        self.emit_event(&GameEvent::DamageDealt {
            source_id: source,
            target: target.clone(),
            amount,
            is_combat,
        });

        let gain = source_controller
            .filter(|_| source_has_lifelink)
            .map(|controller| LifelinkGain { controller, amount });

        self.mark_damage(target, amount, source_has_deathtouch);
        gain
    }

    /// The damage goes to an opponent of `controller` or to a permanent an
    /// opponent of `controller` controls.
    pub(crate) fn damages_an_opponent_of(&self, controller: &str, target: &DamageTarget) -> bool {
        match target {
            DamageTarget::Player(player_id) => player_id != controller,
            DamageTarget::Object(object_id) => self
                .objects
                .get(object_id)
                .is_some_and(|card| card.controller() != controller),
        }
    }

    fn mark_damage(&mut self, target: DamageTarget, amount: u32, source_has_deathtouch: bool) {
        match target {
            // CR 120.3a
            DamageTarget::Player(player_id) => self.lose_life(&player_id, amount),
            DamageTarget::Object(object_id) => {
                let Some(target_types) = self.effective_card(object_id).map(|card| card.card_types)
                else {
                    return;
                };
                let is_creature = target_types.contains(&CardType::Creature);
                let is_planeswalker = target_types.contains(&CardType::Planeswalker);
                let is_battle = target_types.contains(&CardType::Battle);
                let Some(card) = self.objects.get_mut(&object_id) else {
                    return;
                };
                if is_creature {
                    // CR 120.3e
                    card.damage_marked += amount;
                    // CR 702.2b
                    if source_has_deathtouch {
                        card.damaged_by_deathtouch = true;
                    }
                }
                if is_planeswalker {
                    // CR 120.3c
                    card.remove_loyalty(amount);
                }
                if is_battle {
                    // CR 120.3h
                    card.remove_defense(amount);
                }
            }
        }
    }

    /// CR 702.16e: damage that a source with the protected-from quality
    /// would deal to the permanent is prevented.
    fn damage_is_prevented_by_protection(&self, source: ObjectId, object_id: ObjectId) -> bool {
        self.is_protected_from(object_id, source)
    }
}

#[cfg(test)]
mod tests_lifelink;
