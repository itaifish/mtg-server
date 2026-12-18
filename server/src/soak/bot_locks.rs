use crate::game::ability::StaticAbility;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::continuous::RuleAbility;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;
use crate::game::zone::ZoneType;

fn is_bridge_rule(rule: &RuleAbility) -> bool {
    matches!(
        rule,
        RuleAbility::CantAttackIfPowerGreaterThanControllersHand
    )
}

fn is_bridge(definition: &CardDefinition) -> bool {
    definition
        .abilities
        .static_in(ZoneType::Battlefield)
        .iter()
        .any(|ability| matches!(ability, StaticAbility::Rule(rule) if is_bridge_rule(rule)))
}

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
        .filter(|(_, rule)| is_bridge_rule(rule))
        .filter_map(|(source_id, _)| {
            let controller = state.objects.get(&source_id)?.controller();
            let hand = state.player_zones.get(controller)?.hand.len();
            Some((source_id, hand))
        })
        .collect();
    let strongest = creature_powers(state, player).max();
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

/// CR 508.1c: whether casting `object_id` stops more creature power of the
/// opponents than of `player`, counting the hand after the cast. A spell
/// with no Ensnaring Bridge rule always helps.
pub(super) fn lock_helps(state: &GameState, player: &str, object_id: ObjectId) -> bool {
    let Some(card) = state.objects.get(&object_id) else {
        return true;
    };
    if !is_bridge(&card.definition) {
        return true;
    }
    let hand_after_cast = hand_size(state, player) - 1;
    let theirs: i32 = opponents(state, player)
        .map(|opponent| power_stopped(state, opponent, hand_after_cast))
        .sum();
    theirs > power_stopped(state, player, hand_after_cast)
}

/// CR 508.1c: whether `player` controls an Ensnaring Bridge, has more
/// creature power than the opponents together, and a bigger hand lets every
/// creature of theirs that the Bridge stops attack before any creature of
/// the opponents. A bigger hand lets the creatures of every player past the
/// Bridge.
pub(super) fn holds_cards_for_bridge(state: &GameState, player: &str) -> bool {
    let controls_bridge = state.rule_abilities().iter().any(|(source_id, rule)| {
        is_bridge_rule(rule)
            && state
                .objects
                .get(source_id)
                .is_some_and(|source| source.controller() == player)
    });
    if !controls_bridge {
        return false;
    }
    let mine: i32 = creature_powers(state, player).sum();
    let theirs: i32 = opponents(state, player)
        .map(|opponent| creature_powers(state, opponent).sum::<i32>())
        .sum();
    let hand_after_cast = hand_size(state, player) - 1;
    let our_strongest = stopped_powers(state, player, hand_after_cast).max();
    let their_weakest = opponents(state, player)
        .filter_map(|opponent| stopped_powers(state, opponent, hand_after_cast).min())
        .min();
    let frees_ours_first = match (our_strongest, their_weakest) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(ours), Some(theirs)) => ours < theirs,
    };
    mine > theirs && frees_ours_first
}

fn hand_size(state: &GameState, player: &str) -> i32 {
    state.player_zones.get(player).map_or(0, |zones| {
        i32::try_from(zones.hand.len()).unwrap_or(i32::MAX)
    })
}

fn opponents<'a>(state: &'a GameState, player: &'a str) -> impl Iterator<Item = &'a str> {
    state
        .living_turn_order
        .iter()
        .map(String::as_str)
        .filter(move |living| *living != player)
}

/// The power of the creatures of `player` that an Ensnaring Bridge stops
/// while its controller holds `hand` cards.
fn power_stopped(state: &GameState, player: &str, hand: i32) -> i32 {
    stopped_powers(state, player, hand).sum()
}

/// The power of each creature of `player` that an Ensnaring Bridge stops
/// while its controller holds `hand` cards.
fn stopped_powers<'a>(
    state: &'a GameState,
    player: &'a str,
    hand: i32,
) -> impl Iterator<Item = i32> + 'a {
    creature_powers(state, player).filter(move |power| *power > hand)
}

/// The power of each creature `player` controls, at least 0.
fn creature_powers<'a>(state: &'a GameState, player: &'a str) -> impl Iterator<Item = i32> + 'a {
    state
        .battlefield
        .iter()
        .filter(move |id| {
            state
                .objects
                .get(id)
                .is_some_and(|card| card.controller() == player)
        })
        .filter_map(|id| state.effective_card(*id))
        .filter(|card| card.is_creature())
        .filter_map(|card| card.power)
        .map(|power| power.max(0))
}
