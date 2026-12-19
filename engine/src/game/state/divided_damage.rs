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
        let declared: Vec<Option<SpellTarget>> = targets.iter().cloned().map(Some).collect();
        self.deal_declared_divided_damage(source_id, amount, &declared);
    }

    /// CR 601.2d, 608.2b: the damage is divided among every declared
    /// target, and a target that is `None` because it became illegal gets
    /// none of it.
    pub(crate) fn deal_declared_divided_damage(
        &mut self,
        source_id: ObjectId,
        amount: u32,
        declared: &[Option<SpellTarget>],
    ) {
        if declared.is_empty() {
            return;
        }
        let count = u32::try_from(declared.len()).unwrap_or(u32::MAX);
        let share = amount / count;
        let remainder = amount % count;
        for (position, target) in declared.iter().enumerate() {
            let Some(target) = target else {
                continue;
            };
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
