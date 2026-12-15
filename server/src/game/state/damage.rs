use crate::game::card::{CardType, ObjectId};
use crate::game::event::{DamageTarget, GameEvent};
use crate::game::keyword::Keyword;

use super::GameState;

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
    /// the game, is not dealt.
    /// TODO: prevention and replacement effects (e.g., Fog, damage doublers)
    /// TODO: infect
    pub fn deal_damage(
        &mut self,
        source: ObjectId,
        target: DamageTarget,
        amount: u32,
        is_combat: bool,
    ) {
        // CR 120.8
        if amount == 0 {
            return;
        }
        if !self.can_receive_damage(&target) {
            return;
        }
        if let DamageTarget::Object(object_id) = &target {
            if self.damage_is_prevented_by_protection(source, *object_id) {
                return;
            }
        }

        let source_card = self.objects.get(&source);
        let source_controller = source_card.map(|card| card.controller().clone());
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

        // CR 120.3f, 702.15b: lifelink is one life gain event per source.
        if source_has_lifelink {
            if let Some(controller) = &source_controller {
                self.gain_life(controller, amount);
            }
        }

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

    /// CR 702.16e: damage that a source of a protected-from color would
    /// deal to the permanent is prevented.
    fn damage_is_prevented_by_protection(&self, source: ObjectId, object_id: ObjectId) -> bool {
        let Some(source) = self.effective_card(source) else {
            return false;
        };
        let Some(target) = self.effective_card(object_id) else {
            return false;
        };
        source.colors.iter().any(|color| {
            target
                .keywords
                .contains_key(&Keyword::Protection(color.name().to_string()))
        })
    }
}
