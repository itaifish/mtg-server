use crate::game::card::{CardType, ObjectId, Supertype};
use crate::game::counter::CounterType;
use crate::game::event::GameEvent;
use crate::game::mana::{ManaRestriction, ManaType, SpendPurpose};

use super::GameState;

const ELDRAZI: &str = "Eldrazi";

impl GameState {
    /// CR 106.6: what the mana that pays to cast the card is spent on.
    pub fn spell_purpose(&self, object_id: ObjectId) -> SpendPurpose {
        let card = self.effective_card(object_id);
        let is_creature = card
            .as_ref()
            .is_some_and(|card| card.card_types.contains(&CardType::Creature));
        let is_legendary = card
            .as_ref()
            .is_some_and(|card| card.supertypes.contains(&Supertype::Legendary));
        SpendPurpose::Spell {
            is_creature,
            is_colorless_eldrazi: self.is_colorless_eldrazi(object_id),
            is_legendary,
            creature_types: self.creature_types(object_id),
        }
    }

    /// CR 106.6: what the mana that pays for an ability of the object is
    /// spent on.
    pub fn ability_purpose(&self, source_id: ObjectId) -> SpendPurpose {
        SpendPurpose::Ability {
            of_colorless_eldrazi: self.is_colorless_eldrazi(source_id),
            of_land: self
                .effective_card(source_id)
                .is_some_and(|card| card.card_types.contains(&CardType::Land)),
            creature_types: self.creature_types(source_id),
        }
    }

    /// CR 205.3m: the creature types of the object, or none when it is not
    /// a creature.
    fn creature_types(&self, object_id: ObjectId) -> Vec<String> {
        self.effective_card(object_id)
            .filter(|card| card.card_types.contains(&CardType::Creature))
            .map(|card| card.subtypes)
            .unwrap_or_default()
    }

    fn is_colorless_eldrazi(&self, object_id: ObjectId) -> bool {
        self.effective_card(object_id).is_some_and(|card| {
            card.colors.is_empty() && card.subtypes.iter().any(|subtype| subtype == ELDRAZI)
        })
    }

    /// CR 119.3
    /// CR 119.9: gaining 0 life is not a life gain event.
    pub fn gain_life(&mut self, player_id: &str, amount: u32) {
        // CR 119.7
        if amount == 0
            || self.life_total_cant_change(player_id)
            || self.turn_trackers.cant_gain_life.contains(player_id)
        {
            return;
        }
        let Some(player) = self.get_player_mut(player_id) else {
            return;
        };
        player.life_total += amount as i32;
        self.turn_trackers.record_life_gained(player_id, amount);
        self.emit_event(&GameEvent::LifeGained {
            player_id: player_id.to_string(),
            amount,
        });
    }

    /// CR 119.3
    pub fn lose_life(&mut self, player_id: &str, amount: u32) {
        // CR 119.8
        if amount == 0 || self.life_total_cant_change(player_id) {
            return;
        }
        let Some(player) = self.get_player_mut(player_id) else {
            return;
        };
        player.life_total -= amount as i32;
        self.turn_trackers.record_life_lost(player_id, amount);
        self.emit_event(&GameEvent::LifeLost {
            player_id: player_id.to_string(),
            amount,
        });
    }

    /// CR 119.4: a player can pay life only if their life total is at least
    /// the payment.
    /// CR 119.4b: a player can always pay 0 life.
    /// CR 119.8: a player who can't lose life can pay no other amount.
    pub fn can_pay_life(&self, player_id: &str, amount: u32) -> bool {
        if amount == 0 {
            return self.get_player(player_id).is_some();
        }
        self.get_player(player_id)
            .is_some_and(|player| player.life_total >= amount as i32)
            && !self.life_total_cant_change(player_id)
    }

    /// CR 119.4: paying life is losing that much life. Returns false, and
    /// changes nothing, if the player cannot pay.
    pub fn pay_life(&mut self, player_id: &str, amount: u32) -> bool {
        if !self.can_pay_life(player_id, amount) {
            return false;
        }
        self.lose_life(player_id, amount);
        true
    }

    /// CR 107.14
    pub fn gain_energy(&mut self, player_id: &str, amount: u32) {
        let Some(player) = self.get_player_mut(player_id) else {
            return;
        };
        player.energy += amount;
        if amount > 0 {
            self.log_energy_gained(player_id, amount);
        }
    }

    /// CR 107.14: returns false, and changes nothing, if the player has less
    /// energy than `amount`.
    pub fn pay_energy(&mut self, player_id: &str, amount: u32) -> bool {
        let Some(player) = self.get_player_mut(player_id) else {
            return false;
        };
        if player.energy < amount {
            return false;
        }
        player.energy -= amount;
        if amount > 0 {
            self.log_energy_paid(player_id, amount);
        }
        true
    }

    /// CR 106.4
    pub fn empty_mana_pools(&mut self) {
        for player in &mut self.players {
            player.mana_pool.clear();
        }
    }

    /// CR 106
    /// TODO: replacement effects (e.g., Mana Reflection doubles mana)
    pub fn add_mana(&mut self, player_id: &str, mana_type: ManaType, amount: u32) {
        if amount == 0 {
            return;
        }
        if let Some(player) = self.get_player_mut(player_id) {
            player.mana_pool.add(mana_type, amount);
            self.emit_event(&GameEvent::ManaAdded {
                player_id: player_id.to_string(),
                mana_type,
                amount,
            });
        }
    }

    pub fn add_mana_restricted(
        &mut self,
        player_id: &str,
        mana_type: ManaType,
        amount: u32,
        restriction: ManaRestriction,
    ) {
        if amount == 0 {
            return;
        }
        if let Some(player) = self.get_player_mut(player_id) {
            player
                .mana_pool
                .add_restricted(mana_type, amount, restriction);
            self.emit_event(&GameEvent::ManaAdded {
                player_id: player_id.to_string(),
                mana_type,
                amount,
            });
        }
    }

    /// CR 121.1: returns false if the library is empty.
    pub fn draw_card(&mut self, player_id: &str) -> bool {
        // CR 101.2, 121.2b: a player who can't draw does not draw, and
        // does not lose for a draw that did not happen.
        if self.draw_limit_reached(player_id) {
            return false;
        }
        let zones = match self.player_zones.get_mut(player_id) {
            Some(z) => z,
            None => return false,
        };
        match zones.library.pop() {
            Some(id) => {
                zones.hand.insert(id);
                self.turn_trackers.record_card_drawn(player_id);
                self.emit_event(&GameEvent::CardDrawn {
                    player_id: player_id.to_string(),
                });
                true
            }
            None => {
                // CR 704.5b: the loss happens at the next SBA check.
                if let Some(player) = self.get_player_mut(player_id) {
                    player.drew_from_empty_library = true;
                }
                false
            }
        }
    }

    /// CR 121.2: draws `count` cards one at a time. CR 614.1a: an effect
    /// that adds to the draw applies once to the whole draw. Returns the
    /// number of cards drawn.
    pub fn draw_cards(&mut self, player_id: &str, count: u32) -> u32 {
        if count == 0 {
            return 0;
        }
        let total = count.saturating_add(self.extra_cards_per_draw(player_id));
        let mut drawn = 0;
        for _ in 0..total {
            if self.draw_card(player_id) {
                drawn += 1;
            }
        }
        drawn
    }

    /// CR 122.6: puts counters on a permanent, which abilities can trigger
    /// on. It does nothing to an object that is not on the battlefield.
    pub fn put_counters(&mut self, object_id: ObjectId, counter: CounterType, count: u32) {
        if count == 0 || !self.battlefield.contains(&object_id) {
            return;
        }
        let Some(card) = self.objects.get_mut(&object_id) else {
            return;
        };
        card.add_counters(counter.clone(), count);
        self.log_counters_put(object_id, &counter, count);
        self.emit_event(&GameEvent::CountersPut { object_id, counter });
    }
}
