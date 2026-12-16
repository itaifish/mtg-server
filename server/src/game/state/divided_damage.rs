use crate::game::card::ObjectId;
use crate::game::event::DamageTarget;
use crate::game::stack::SpellTarget;

use super::GameState;

impl GameState {
    /// CR 119.1a: the damage of a source is divided as its controller
    /// chose among the targets. Each target gets a share, and the first
    /// ones get the remainder.
    pub(crate) fn deal_divided_damage(
        &mut self,
        source_id: ObjectId,
        amount: u32,
        targets: &[SpellTarget],
    ) {
        if targets.is_empty() {
            return;
        }
        let count = u32::try_from(targets.len()).unwrap_or(u32::MAX);
        let share = amount / count;
        let remainder = amount % count;
        for (position, target) in targets.iter().enumerate() {
            let position = u32::try_from(position).unwrap_or(u32::MAX);
            let extra = u32::from(position < remainder);
            let target = match target {
                SpellTarget::Player(player_id) => DamageTarget::Player(player_id.clone()),
                SpellTarget::Object(object_id) => DamageTarget::Object(*object_id),
            };
            self.deal_damage(source_id, target, share + extra, false);
        }
    }
}
