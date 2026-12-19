use crate::game::state::GameState;

use super::RuleAbility;

impl GameState {
    /// CR 614.1a, 616.1: the cards each replacement effect of a permanent
    /// `player_id` controls adds to one draw of that player. Each effect
    /// applies once, and reads the hand as it is before the draw.
    pub fn extra_cards_per_draw(&self, player_id: &str) -> u32 {
        let hand = u32::try_from(self.hand_size(player_id)).unwrap_or(u32::MAX);
        self.rule_abilities()
            .into_iter()
            .filter_map(|(source_id, rule)| match rule {
                RuleAbility::DrawsExtraWithSmallHand {
                    hand_at_most,
                    extra,
                } => {
                    let source = self.objects.get(&source_id)?;
                    (source.controller() == player_id && hand <= hand_at_most).then_some(extra)
                }
                _ => None,
            })
            .sum()
    }
}
