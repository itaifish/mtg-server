use mtg_server_sdk::model as api;
use mtg_server_sdk::output::GetGameStateOutput;

use crate::game::card::{CardInstance, ObjectId};
use crate::game::mana::ManaCost;
use crate::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use crate::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use crate::game::state::{
    AttackTarget, AttackerInfo, BlockerInfo, ChoiceKind, CombatState, GameState, GameStatus,
    PendingChoice, Player,
};

const UNKNOWN_SOURCE_NAME: &str = "Unknown";

/// Builds the view of the game for one caller.
///
/// `viewer` is the player the caller proved to be, or `None` for a caller
/// with no player token. A hand is hidden information (CR 400.2), so the
/// response holds the hand of `viewer` and of nobody else.
pub fn game_state_output(state: &GameState, viewer: Option<&str>) -> GetGameStateOutput {
    let in_progress = state.status == GameStatus::InProgress;

    GetGameStateOutput {
        game_id: state.game_id.clone(),
        status: state.status.into(),
        players: state
            .players
            .iter()
            .map(|player| player_info(player, state))
            .collect(),
        turn_number: state.turn_number as i32,
        action_count: state.action_count as i32,
        priority_player_id: in_progress.then(|| state.priority_player().id.clone()),
        active_player_id: in_progress.then(|| state.active_player().id.clone()),
        play_order_chooser_id: state.play_order_chooser.clone(),
        battlefield: Some(
            state
                .battlefield
                .iter()
                .filter_map(|id| api::PermanentInfo::try_from(state.objects.get(id)?).ok())
                .collect(),
        ),
        hand: viewer
            .and_then(|player_id| state.player_zones.get(player_id))
            .map(|zones| card_infos(state, &zones.hand)),
        graveyards: Some(
            state
                .player_zones
                .iter()
                .map(|(player_id, zones)| api::PlayerZoneEntry {
                    player_id: player_id.clone(),
                    cards: card_infos(state, &zones.graveyard),
                })
                .collect(),
        ),
        exile: Some(card_infos(state, &state.exile)),
        command: Some(card_infos(state, &state.command)),
        stack: Some(
            state
                .stack
                .entries()
                .iter()
                .map(|entry| stack_entry_info(state, entry))
                .collect(),
        ),
        phase: state.phase.into(),
        lands_played_this_turn: state.lands_played_this_turn as i32,
        combat: state.combat.as_ref().map(Into::into),
        pending_choice: state.pending_choice.as_ref().map(Into::into),
    }
}

fn card_infos<'a>(
    state: &GameState,
    ids: impl IntoIterator<Item = &'a ObjectId>,
) -> Vec<api::CardInfo> {
    ids.into_iter()
        .filter_map(|id| state.objects.get(id).map(Into::into))
        .collect()
}

fn player_info(player: &Player, state: &GameState) -> api::PlayerInfo {
    let zones = state.player_zones.get(&player.id);
    api::PlayerInfo {
        player_id: player.id.clone(),
        name: player.name.clone(),
        life_total: player.life_total,
        ready: player.pregame.ready,
        hand_size: zones.map_or(0, |z| z.hand.len() as i32),
        library_size: zones.map_or(0, |z| z.library.len() as i32),
        poison_counters: player.poison_counters as i32,
        mulligan_count: player.pregame.mulligan_count as i32,
        has_kept: player.pregame.has_kept,
        energy: player.energy as i32,
        mana_pool: (&player.mana_pool).into(),
    }
}

fn stack_entry_info(state: &GameState, entry: &StackEntry) -> api::StackEntryInfo {
    let (source_id, object_id, ability_text) = match &entry.kind {
        StackEntryKind::Spell { object_id } => (object_id, Some(*object_id as i64), None),
        StackEntryKind::Ability {
            source_id,
            description,
            ..
        } => (source_id, None, Some(description.clone())),
    };
    let source = state.objects.get(source_id);
    let source_name = source.map(|card| card.definition.name.as_str());
    let name = match &entry.kind {
        StackEntryKind::Spell { .. } => source_name.unwrap_or_default().to_string(),
        StackEntryKind::Ability { .. } => {
            format!("{} ability", source_name.unwrap_or(UNKNOWN_SOURCE_NAME))
        }
    };

    api::StackEntryInfo {
        name,
        controller: entry.controller.clone(),
        object_id,
        oracle_id: source.map(|card| card.definition.oracle_id.clone()),
        ability_text,
        targets: entry.targets.iter().map(Into::into).collect(),
    }
}

fn card_type_names(card: &CardInstance) -> Vec<String> {
    card.definition
        .card_types
        .iter()
        .map(|card_type| format!("{card_type:?}"))
        .collect()
}

impl From<&CardInstance> for api::CardInfo {
    fn from(card: &CardInstance) -> Self {
        let mana_cost = card.definition.mana_cost.as_ref();
        Self {
            object_id: card.id as i64,
            name: card.definition.name.clone(),
            oracle_id: card.definition.oracle_id.clone(),
            card_types: card_type_names(card),
            mana_cost: mana_cost.map(ManaCost::symbol_strings),
            mana_value: mana_cost.map_or(0, |cost| cost.mana_value() as i32),
        }
    }
}

impl TryFrom<&CardInstance> for api::PermanentInfo {
    type Error = &'static str;

    fn try_from(card: &CardInstance) -> Result<Self, Self::Error> {
        if !card.definition.card_types.iter().any(|t| t.is_permanent()) {
            return Err("not a permanent");
        }
        Ok(Self {
            object_id: card.id as i64,
            name: card.definition.name.clone(),
            oracle_id: card.definition.oracle_id.clone(),
            controller: card.controller().clone(),
            owner: card.owner.clone(),
            card_types: card_type_names(card),
            subtypes: card.definition.subtypes.clone(),
            power: card.definition.power,
            toughness: card.definition.toughness,
            effective_power: card.effective_power(),
            effective_toughness: card.effective_toughness(),
            tapped: card.tapped,
            summoning_sick: card.is_summoning_sick(),
            damage_marked: card.damage_marked as i32,
            counters: card
                .counters
                .iter()
                .map(|counter| api::CounterInfo {
                    counter_type: format!("{:?}", counter.counter_type),
                    count: counter.count as i32,
                })
                .collect(),
            keywords: card
                .keywords
                .keys()
                .map(|keyword| format!("{keyword:?}"))
                .collect(),
        })
    }
}

impl From<&PendingChoice> for api::PendingChoiceInfo {
    fn from(choice: &PendingChoice) -> Self {
        Self {
            player_id: choice.player_id.clone(),
            prompt: choice.prompt.clone(),
            choice_type: match &choice.kind {
                ChoiceKind::YesNo { .. } => api::ChoiceType::YesNo,
                ChoiceKind::PickOne { .. } => api::ChoiceType::PickOne,
                ChoiceKind::ChooseObjects { .. } => api::ChoiceType::ChooseObjects,
            },
        }
    }
}

impl From<Phase> for api::GamePhase {
    fn from(phase: Phase) -> Self {
        match phase {
            Phase::Beginning(BeginningStep::Untap) => Self::Untap,
            Phase::Beginning(BeginningStep::Upkeep) => Self::Upkeep,
            Phase::Beginning(BeginningStep::Draw) => Self::Draw,
            Phase::PrecombatMain => Self::PrecombatMain,
            Phase::Combat(CombatStep::BeginningOfCombat) => Self::BeginningOfCombat,
            Phase::Combat(CombatStep::DeclareAttackers) => Self::DeclareAttackers,
            Phase::Combat(CombatStep::DeclareBlockers) => Self::DeclareBlockers,
            Phase::Combat(CombatStep::FirstStrikeDamage) => Self::FirstStrikeDamage,
            Phase::Combat(CombatStep::CombatDamage) => Self::CombatDamage,
            Phase::Combat(CombatStep::EndOfCombat) => Self::EndOfCombat,
            Phase::PostcombatMain => Self::PostcombatMain,
            Phase::Ending(EndingStep::End) => Self::EndStep,
            Phase::Ending(EndingStep::Cleanup) => Self::Cleanup,
        }
    }
}

impl From<&CombatState> for api::CombatInfo {
    fn from(combat: &CombatState) -> Self {
        Self {
            attackers: combat.attackers.iter().map(Into::into).collect(),
            blockers: combat.blockers.iter().map(Into::into).collect(),
        }
    }
}

impl From<&AttackerInfo> for api::CombatAttackerInfo {
    fn from(attacker: &AttackerInfo) -> Self {
        Self {
            object_id: attacker.object_id as i64,
            // The API can name only a player as the attack target.
            target_player_id: match &attacker.target {
                AttackTarget::Player(player_id) => player_id.clone(),
                _ => String::new(),
            },
        }
    }
}

impl From<&BlockerInfo> for api::CombatBlockerInfo {
    fn from(blocker: &BlockerInfo) -> Self {
        Self {
            object_id: blocker.object_id as i64,
            blocking_id: blocker.blocking as i64,
        }
    }
}

impl From<&SpellTarget> for api::SpellTarget {
    fn from(target: &SpellTarget) -> Self {
        match target {
            SpellTarget::Player(player_id) => Self::Player(api::PlayerTarget {
                player_id: player_id.clone(),
            }),
            SpellTarget::Object(object_id) => Self::Object(api::ObjectTarget {
                object_id: *object_id as i64,
            }),
        }
    }
}
