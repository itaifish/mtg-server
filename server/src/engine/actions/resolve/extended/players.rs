use crate::engine::actions::ActionError;
use crate::game::card::{ObjectId, PlayerId};
use crate::game::continuous::{Duration, RuleEffectKind};
use crate::game::effect::extended::{ExtendedEffect, PlayerRef};
use crate::game::event::DamageTarget;
use crate::game::state::{AttackTarget, GameState, ResolutionContext};
use crate::game::zone::ZoneType;

use super::super::refs::{eval_value, referenced_players};
use super::unhandled;

/// Effects on players and the cards they hold.
pub(super) fn resolve(
    state: &mut GameState,
    effect: &ExtendedEffect,
    context: &ResolutionContext,
) -> Result<(), ActionError> {
    match effect {
        ExtendedEffect::DamagePlayers { amount, player } => {
            let amount = eval_value(state, amount, context)?;
            for player_id in referenced_players(state, player, context) {
                let target = DamageTarget::Player(player_id);
                state.deal_damage(context.source_id, target, amount, false);
            }
        }
        ExtendedEffect::ExileGraveyard { player } => {
            for player_id in referenced_players(state, player, context) {
                let cards = state
                    .player_zones
                    .get(&player_id)
                    .map(|zones| zones.graveyard.clone())
                    .unwrap_or_default();
                for card in cards {
                    state.move_object(card, ZoneType::Exile);
                }
            }
        }
        ExtendedEffect::ExileTopOfLibrary {
            player,
            count,
            may_cast,
        } => {
            let caster = may_cast.then_some(&context.controller);
            for player_id in named_players(state, player, context) {
                exile_top_of_library(state, &player_id, *count, caster);
            }
        }
        ExtendedEffect::PlayerCantCastSpells { player } => {
            for player_id in referenced_players(state, player, context) {
                state.add_rule_effect(
                    RuleEffectKind::PlayerCantCastSpells(player_id),
                    Duration::UntilEndOfTurn,
                );
            }
        }
        ExtendedEffect::CreaturesCantAttack => {
            state.add_rule_effect(
                RuleEffectKind::CreaturesCantAttack,
                Duration::UntilEndOfTurn,
            );
        }
        ExtendedEffect::NoMaximumHandSize { player } => {
            for player_id in referenced_players(state, player, context) {
                if let Some(player) = state.get_player_mut(&player_id) {
                    player.maximum_hand_size = None;
                }
            }
        }
        _ => return Err(unhandled(effect)),
    }
    Ok(())
}

fn named_players(
    state: &GameState,
    player: &PlayerRef,
    context: &ResolutionContext,
) -> Vec<PlayerId> {
    match player {
        PlayerRef::Spec(spec) => referenced_players(state, spec, context),
        PlayerRef::Bound(player_id) => vec![player_id.clone()],
        PlayerRef::EventPlayer => vec![],
        PlayerRef::DefendingPlayer => defending_player(state, context.source_id)
            .into_iter()
            .collect(),
    }
}

/// CR 506.2: the player that `attacker` attacks, or the controller of the
/// planeswalker or battle that it attacks.
pub(super) fn defending_player(state: &GameState, attacker: ObjectId) -> Option<PlayerId> {
    let combat = state.combat.as_ref()?;
    let info = combat
        .attackers
        .iter()
        .find(|info| info.object_id == attacker)?;
    match &info.target {
        AttackTarget::Player(player_id) => Some(player_id.clone()),
        AttackTarget::Planeswalker(object_id) | AttackTarget::Battle(object_id) => state
            .objects
            .get(object_id)
            .map(|card| card.controller().clone()),
    }
}

/// With `may_cast`, that player may cast the exiled cards until end of
/// turn (CR 601.3b).
fn exile_top_of_library(
    state: &mut GameState,
    player_id: &str,
    count: u32,
    may_cast: Option<&PlayerId>,
) {
    for _ in 0..count {
        let top = state
            .player_zones
            .get(player_id)
            .and_then(|zones| zones.library.last().copied());
        let Some(card) = top else {
            return;
        };
        state.move_object(card, ZoneType::Exile);
        if let (Some(caster), Some(object)) = (may_cast, state.object_epoch(card)) {
            state.add_rule_effect(
                RuleEffectKind::MayCast {
                    object,
                    player: caster.clone(),
                },
                Duration::UntilEndOfTurn,
            );
        }
    }
}
