use crate::game::card::ObjectId;
use crate::game::continuous::RuleAbility;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

/// CR 508.1c: the candidates that are permanents with an Ensnaring Bridge
/// rule that stops at least one creature of `player` from attacking now.
pub(super) fn attack_locks<'a>(
    state: &GameState,
    player: &str,
    candidates: &[&'a SpellTarget],
) -> Vec<&'a SpellTarget> {
    let locks: Vec<(ObjectId, usize)> = state
        .rule_abilities()
        .into_iter()
        .filter(|(_, rule)| {
            matches!(
                rule,
                RuleAbility::CantAttackIfPowerGreaterThanControllersHand
            )
        })
        .filter_map(|(source_id, _)| {
            let controller = state.objects.get(&source_id)?.controller();
            let hand = state.player_zones.get(controller)?.hand.len();
            Some((source_id, hand))
        })
        .collect();
    let strongest = strongest_power(state, player);
    candidates
        .iter()
        .copied()
        .filter(|target| match target {
            SpellTarget::Object(id) => locks.iter().any(|(source_id, hand)| {
                source_id == id && strongest.is_some_and(|power| power > *hand as i32)
            }),
            SpellTarget::Player(_) => false,
        })
        .collect()
}

/// The greatest power among the creatures `player` controls.
fn strongest_power(state: &GameState, player: &str) -> Option<i32> {
    state
        .battlefield
        .iter()
        .filter(|id| {
            state
                .objects
                .get(id)
                .is_some_and(|card| card.controller() == player)
        })
        .filter_map(|id| state.effective_card(*id))
        .filter(|card| card.is_creature())
        .filter_map(|card| card.power)
        .max()
}
