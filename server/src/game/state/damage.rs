use crate::game::card::ObjectId;
use crate::game::event::{DamageTarget, GameEvent};

use super::GameState;

impl GameState {
    /// CR 120: `source` deals `amount` damage to `target`. Damage to an
    /// object that is not on the battlefield, or to a player who is not in
    /// the game, is not dealt.
    /// TODO: prevention and replacement effects (e.g., Fog, damage doublers)
    /// TODO: lifelink, deathtouch, infect, and damage to planeswalkers and battles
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
        let can_receive = match &target {
            DamageTarget::Player(player_id) => self.has_player(player_id),
            DamageTarget::Object(object_id) => {
                self.battlefield.contains(object_id) && self.objects.contains_key(object_id)
            }
        };
        if !can_receive {
            return;
        }

        // CR 120.4b: abilities that trigger on damage trigger before the
        // damage has its results.
        self.emit_event(&GameEvent::DamageDealt {
            source_id: source,
            target: target.clone(),
            amount,
            is_combat,
        });

        match target {
            // CR 120.3a
            DamageTarget::Player(player_id) => self.lose_life(&player_id, amount),
            // CR 120.3e
            DamageTarget::Object(object_id) => {
                if let Some(card) = self.objects.get_mut(&object_id) {
                    card.damage_marked += amount;
                }
            }
        }
    }

    /// Makes a player lose life as the result of damage, with no
    /// `DamageDealt` event. For a caller that cannot name the source of the
    /// damage. A caller that can name the source uses `deal_damage`.
    pub fn deal_damage_to_player(&mut self, player_id: &str, amount: u32) {
        self.lose_life(player_id, amount);
    }
}
