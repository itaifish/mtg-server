use mtg_engine::deck::format::Format;
use mtg_engine::game::card::{CardDefinition, CardInstance, CardType, ObjectId};
use mtg_engine::game::continuous::EffectiveCard;
use mtg_engine::game::counter::{CounterEntry, CounterKind};
use mtg_engine::game::effect::extended::{ExtendedAnswer, NameChoicePurpose};
use mtg_engine::game::keyword::Keyword;
use mtg_engine::game::mana::{Color, ManaCost};
use mtg_engine::game::phases_and_steps::{BeginningStep, CombatStep, EndingStep, Phase};
use mtg_engine::game::stack::{SpellTarget, StackEntry, StackEntryKind};
use mtg_engine::game::state::{
    is_face_down, AnswerContinuation, AttackTarget, AttackerInfo, BlockerInfo, CombatState,
    DecisionKind, GameState, GameStatus, LogEntry, PendingDecision, Player, ResolutionContext,
};
use mtg_engine::game::zone::ZoneType;
use mtg_server_sdk::model as api;
use mtg_server_sdk::output::GetGameStateOutput;

use crate::conversions::{Convert, ConvertInto};

const UNKNOWN_SOURCE_NAME: &str = "Unknown";

/// CR 105.1: the five colors in white, blue, black, red, green order, with
/// the name the API has for each.
const CARD_COLORS: [(Color, api::CardColor); 5] = [
    (Color::White, api::CardColor::White),
    (Color::Blue, api::CardColor::Blue),
    (Color::Black, api::CardColor::Black),
    (Color::Red, api::CardColor::Red),
    (Color::Green, api::CardColor::Green),
];

const COUNTER_KINDS: [(CounterKind, api::CounterKind); 13] = [
    (
        CounterKind::PowerToughness,
        api::CounterKind::PowerToughness,
    ),
    (CounterKind::Keyword, api::CounterKind::Keyword),
    (CounterKind::Shield, api::CounterKind::Shield),
    (CounterKind::Stun, api::CounterKind::Stun),
    (CounterKind::Loyalty, api::CounterKind::Loyalty),
    (CounterKind::Defense, api::CounterKind::Defense),
    (CounterKind::Finality, api::CounterKind::Finality),
    (CounterKind::Named, api::CounterKind::Named),
    (CounterKind::ChosenColor, api::CounterKind::ChosenColor),
    (CounterKind::ChosenName, api::CounterKind::ChosenName),
    (
        CounterKind::ChosenCreatureType,
        api::CounterKind::ChosenName,
    ),
    (CounterKind::ChosenNumber, api::CounterKind::ChosenNumber),
    (CounterKind::LinkedCard, api::CounterKind::LinkedCard),
];

fn counter_kind(kind: CounterKind) -> api::CounterKind {
    COUNTER_KINDS
        .iter()
        .find(|(engine, _)| *engine == kind)
        .map_or(api::CounterKind::Named, |(_, api_kind)| api_kind.clone())
}

fn card_color(color: Color) -> Option<api::CardColor> {
    CARD_COLORS
        .iter()
        .find(|(engine, _)| *engine == color)
        .map(|(_, card_color)| card_color.clone())
}

/// Builds the view of the game for one caller.
///
/// `viewer` is the player the caller proved to be, or `None` for a caller
/// with no player token. A hand is hidden information (CR 400.2), so the
/// response holds the hand of `viewer` and of nobody else.
#[cfg(test)]
pub fn game_state_output(state: &GameState, viewer: Option<&str>) -> GetGameStateOutput {
    game_state_output_for_format(state, viewer, Format::Standard)
}

/// Builds the view of the game with the format the lobby stored.
pub fn game_state_output_for_format(
    state: &GameState,
    viewer: Option<&str>,
    format: Format,
) -> GetGameStateOutput {
    let in_progress = state.status == GameStatus::InProgress;

    GetGameStateOutput {
        game_id: state.game_id.clone(),
        format: format.convert_into(),
        status: state.status.convert_into(),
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
                .filter_map(|id| permanent_info(state, state.objects.get(id)?, viewer))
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
        phase: state.phase.convert_into(),
        lands_played_this_turn: state.lands_played_this_turn as i32,
        combat: state.combat.as_ref().map(ConvertInto::convert_into),
        pending_decision: state
            .pending_decision
            .as_ref()
            .filter(|decision| Some(decision.player_id.as_str()) == viewer)
            .map(|decision| pending_decision_info(state, decision)),
        awaiting_decision: state.pending_decision.as_ref().map(awaiting_decision_info),
        recent_events: state
            .event_log
            .entries()
            .map(ConvertInto::convert_into)
            .collect(),
        not_modified: None,
        clock: None,
        auto_pass: viewer
            .and_then(|player_id| state.get_player(player_id))
            .map(|player| (&player.auto_pass).convert_into()),
    }
}

/// The decision as seen by the player who must answer it. The caller has
/// already checked that the viewer is that player.
pub fn pending_decision_info(
    state: &GameState,
    decision: &PendingDecision,
) -> api::PendingDecisionInfo {
    api::PendingDecisionInfo {
        player_id: decision.player_id.clone(),
        prompt: decision.prompt.clone(),
        decision: decision_info(state, decision),
        source_name: decision_source(state, decision)
            .and_then(|object_id| state.objects.get(&object_id))
            .map(|card| {
                entering_face(card, &decision.continuation.answer)
                    .name
                    .clone()
            }),
    }
}

/// CR 712.12: a modal double-faced card played as a land waits for its
/// entry payment with the front face up, and enters with the land face up.
fn entering_face<'a>(card: &'a CardInstance, answer: &AnswerContinuation) -> &'a CardDefinition {
    match (answer, card.definition.back_face.as_deref()) {
        (
            AnswerContinuation::EnterBattlefield {
                back_face_up: true, ..
            },
            Some(back),
        ) => back,
        _ => &card.definition,
    }
}

/// The object whose spell or ability asks, when one does.
fn decision_source(state: &GameState, decision: &PendingDecision) -> Option<ObjectId> {
    let continuation = &decision.continuation;
    match &continuation.answer {
        // CR 601.2: a choice of a cast comes from the card that is being
        // cast, also when another spell or ability resolves around it.
        AnswerContinuation::Extended(ExtendedAnswer::Cast { request, .. }) => {
            Some(request.object_id)
        }
        // CR 603.3d: the trigger is not on the stack yet.
        AnswerContinuation::TriggerTargets { trigger_index }
        | AnswerContinuation::TriggerModes { trigger_index } => state
            .pending_triggers
            .get(*trigger_index)
            .map(|trigger| trigger.source_id),
        // CR 614.12: a choice made as a permanent enters comes from that
        // permanent, also when a spell or ability puts it onto the
        // battlefield.
        AnswerContinuation::EnterBattlefield { object_id, .. }
        | AnswerContinuation::Extended(
            ExtendedAnswer::NumberAsEnters { object_id, .. }
            | ExtendedAnswer::ColorAsEnters { object_id, .. }
            | ExtendedAnswer::CreatureTypeAsEnters { object_id, .. }
            | ExtendedAnswer::CopyAsEnters { object_id, .. }
            | ExtendedAnswer::NameChoice {
                purpose: NameChoicePurpose::AsEnters { object_id, .. },
                ..
            },
        ) => Some(*object_id),
        _ => (continuation.context != ResolutionContext::default())
            .then_some(continuation.context.source_id),
    }
}

/// Who the game waits on and the kind of question, for every viewer. The
/// prompt, the source and the options stay with the deciding player.
fn awaiting_decision_info(decision: &PendingDecision) -> api::AwaitingDecisionInfo {
    let kind = match decision.kind {
        DecisionKind::YesNo => api::DecisionKind::YesNo,
        DecisionKind::ChooseObjects { .. } => api::DecisionKind::ChooseObjects,
        DecisionKind::ChooseNumber { .. } => api::DecisionKind::ChooseNumber,
        DecisionKind::ChooseMode { .. } => api::DecisionKind::ChooseMode,
        DecisionKind::OrderObjects { .. } => api::DecisionKind::OrderObjects,
    };
    api::AwaitingDecisionInfo {
        player_id: decision.player_id.clone(),
        kind,
    }
}

fn decision_info(state: &GameState, decision: &PendingDecision) -> api::Decision {
    match &decision.kind {
        DecisionKind::YesNo => api::Decision::YesNo(api::YesNoDecision {}),
        DecisionKind::ChooseObjects {
            min,
            max,
            legal,
            reveal_hidden,
            allow_repeats,
        } => {
            let mut cards = visible_decision_cards(state, legal, *reveal_hidden);
            if *reveal_hidden {
                let revealed: Vec<ObjectId> = decision
                    .continuation
                    .answer
                    .revealed_cards()
                    .iter()
                    .copied()
                    .filter(|id| !cards.iter().any(|card| card.object_id == *id as i64))
                    .collect();
                cards.extend(card_infos(state, &revealed));
            }
            api::Decision::ChooseObjects(api::ChooseObjectsDecision {
                min: *min as i32,
                max: *max as i32,
                legal_targets: legal.iter().map(ConvertInto::convert_into).collect(),
                cards,
                reveal_hidden: *reveal_hidden,
                allow_repeats: *allow_repeats,
            })
        }
        DecisionKind::ChooseNumber { min, max } => {
            api::Decision::ChooseNumber(api::ChooseNumberDecision {
                min: *min as i32,
                max: *max as i32,
            })
        }
        DecisionKind::ChooseMode { min, max, options } => {
            api::Decision::ChooseMode(api::ChooseModeDecision {
                min: *min as i32,
                max: *max as i32,
                options: options
                    .iter()
                    .map(|label| api::DecisionModeOption {
                        label: label.clone(),
                    })
                    .collect(),
            })
        }
        DecisionKind::OrderObjects { objects } => {
            api::Decision::OrderObjects(api::OrderObjectsDecision {
                object_ids: objects.iter().map(|id| *id as i64).collect(),
                cards: card_infos(state, objects),
            })
        }
    }
}

/// Card details for the legal objects the decider may see. A hidden-zone
/// card appears only when the decision reveals it; the response itself is
/// already restricted to the deciding player.
fn visible_decision_cards(
    state: &GameState,
    legal: &[SpellTarget],
    reveal_hidden: bool,
) -> Vec<api::CardInfo> {
    let mut cards: Vec<api::CardInfo> = vec![];
    for target in legal {
        let SpellTarget::Object(object_id) = target else {
            continue;
        };
        if cards.iter().any(|card| card.object_id == *object_id as i64) {
            continue;
        }
        let (Some(card), Some(effective)) = (
            state.objects.get(object_id),
            state.effective_card(*object_id),
        ) else {
            continue;
        };
        let hidden = matches!(
            state.find_zone(*object_id).map(|(zone, _)| zone),
            Some(ZoneType::Hand | ZoneType::Library)
        );
        if hidden && !reveal_hidden {
            continue;
        }
        cards.push(card_info(card, &effective));
    }
    cards
}

fn card_infos<'a>(
    state: &GameState,
    ids: impl IntoIterator<Item = &'a ObjectId>,
) -> Vec<api::CardInfo> {
    state
        .effective_cards(ids)
        .iter()
        .filter_map(|(id, effective)| Some(card_info(state.objects.get(id)?, effective)))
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
        mana_pool: (&player.mana_pool).convert_into(),
        has_lost: player.has_lost,
        conceded: player.conceded.then_some(true),
    }
}

fn stack_entry_info(state: &GameState, entry: &StackEntry) -> api::StackEntryInfo {
    let (source_id, object_id, ability_text) = match &entry.kind {
        StackEntryKind::Spell { object_id } => (object_id, Some(*object_id as i64), None),
        // CR 113.7, 115.1: an ability on the stack is an object that a spell
        // such as Consign to Memory can target by this id.
        StackEntryKind::Ability {
            source_id,
            description,
            ..
        } => (source_id, Some(entry.id as i64), Some(description.clone())),
    };
    let source = state.objects.get(source_id);
    let source_name = source.map(|card| card.definition.name.as_str());
    let name = match &entry.kind {
        StackEntryKind::Spell { .. } => source_name.unwrap_or_default().to_string(),
        StackEntryKind::Ability { .. } => {
            format!("{} ability", source_name.unwrap_or(UNKNOWN_SOURCE_NAME))
        }
    };

    // CR 604.3
    let spell = match &entry.kind {
        StackEntryKind::Spell { object_id } => state.effective_card(*object_id),
        StackEntryKind::Ability { .. } => None,
    };

    api::StackEntryInfo {
        name,
        controller: entry.controller.clone(),
        object_id,
        oracle_id: source.map(|card| card.definition.oracle_id.clone()),
        ability_text,
        targets: entry
            .targets
            .iter()
            .map(ConvertInto::convert_into)
            .collect(),
        effective_power: spell.as_ref().and_then(|spell| spell.power),
        effective_toughness: spell.as_ref().and_then(|spell| spell.toughness),
    }
}

/// CR 604.3: the card with the power and toughness it has in the zone it
/// is in.
fn card_info(card: &CardInstance, effective: &EffectiveCard) -> api::CardInfo {
    let counters: Vec<api::CounterInfo> = card.counters.iter().map(counter_info).collect();
    api::CardInfo {
        effective_power: effective.power,
        effective_toughness: effective.toughness,
        counters: (!counters.is_empty()).then_some(counters),
        ..card.convert_into()
    }
}

/// The values printed on the card. `card_info` adds the power and
/// toughness, which depend on the game.
impl Convert<&CardInstance> for api::CardInfo {
    fn convert(card: &CardInstance) -> Self {
        printed_card_info(card.id, &card.definition)
    }
}

fn printed_card_info(object_id: ObjectId, definition: &CardDefinition) -> api::CardInfo {
    let mana_cost = definition.mana_cost.as_ref();
    api::CardInfo {
        object_id: object_id as i64,
        name: definition.name.clone(),
        oracle_id: definition.oracle_id.clone(),
        card_types: definition
            .card_types
            .iter()
            .map(|card_type| format!("{card_type:?}"))
            .collect(),
        mana_cost: mana_cost.map(ManaCost::symbol_strings),
        mana_value: mana_cost.map_or(0, |cost| cost.mana_value() as i32),
        effective_power: None,
        effective_toughness: None,
        counters: None,
    }
}

/// CR 122.1
fn counter_info(counter: &CounterEntry) -> api::CounterInfo {
    let counter_type = &counter.counter_type;
    let modifier = counter_type.pt_modifier();
    api::CounterInfo {
        counter_type: format!("{counter_type:?}"),
        count: counter.count as i32,
        kind: counter_kind(counter_type.kind()),
        label: counter_type.display_label(),
        power_delta: modifier.map(|modifier| modifier.power),
        toughness_delta: modifier.map(|modifier| modifier.toughness),
        chosen_color: counter_type.chosen_color().and_then(card_color),
    }
}

/// CR 708.5: the card a face-down permanent is, for the player who
/// controls it and nobody else.
fn face_down_card(card: &CardInstance, viewer: Option<&str>) -> Option<api::CardInfo> {
    if !is_face_down(card) || viewer != Some(card.controller().as_str()) {
        return None;
    }
    let hidden = card.copied_card.as_deref()?;
    Some(api::CardInfo {
        effective_power: hidden.power,
        effective_toughness: hidden.toughness,
        ..printed_card_info(card.id, hidden)
    })
}

/// CR 613: a permanent as the players see it, after continuous effects.
/// `power` and `toughness` are the printed values. `None` for an object
/// that is not a permanent.
fn permanent_info(
    state: &GameState,
    card: &CardInstance,
    viewer: Option<&str>,
) -> Option<api::PermanentInfo> {
    let effective = state.effective_card(card.id)?;
    if !effective.card_types.iter().any(|t| t.is_permanent()) {
        return None;
    }
    Some(api::PermanentInfo {
        object_id: card.id as i64,
        name: card.definition.name.clone(),
        oracle_id: card.definition.oracle_id.clone(),
        controller: card.controller().clone(),
        owner: card.owner.clone(),
        card_types: effective
            .card_types
            .iter()
            .map(|card_type| format!("{card_type:?}"))
            .collect(),
        subtypes: effective.subtypes.clone(),
        power: card.definition.power,
        toughness: card.definition.toughness,
        effective_power: effective.power,
        effective_toughness: effective.toughness,
        tapped: card.tapped,
        // CR 302.6, 702.10b
        summoning_sick: card.summoning_sick && !effective.has_keyword(&Keyword::Haste),
        damage_marked: card.damage_marked as i32,
        counters: card.counters.iter().map(counter_info).collect(),
        // CR 306.5c
        loyalty: effective
            .card_types
            .contains(&CardType::Planeswalker)
            .then_some(card.total_loyalty() as i32),
        keywords: effective
            .keywords
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(keyword, _)| format!("{keyword:?}"))
            .collect(),
        colors: Some(
            CARD_COLORS
                .iter()
                .filter(|(color, _)| effective.colors.contains(color))
                .map(|(_, card_color)| card_color.clone())
                .collect(),
        ),
        face_down_card: face_down_card(card, viewer),
    })
}

impl Convert<&LogEntry> for api::GameLogEntry {
    fn convert(entry: &LogEntry) -> Self {
        Self {
            sequence: entry.sequence as i64,
            text: entry.display_text(),
        }
    }
}

impl Convert<Phase> for api::GamePhase {
    fn convert(phase: Phase) -> Self {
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

impl Convert<&CombatState> for api::CombatInfo {
    fn convert(combat: &CombatState) -> Self {
        Self {
            attackers: combat
                .attackers
                .iter()
                .map(ConvertInto::convert_into)
                .collect(),
            blockers: combat
                .blockers
                .iter()
                .filter(|blocker| !blocker.removed)
                .map(ConvertInto::convert_into)
                .collect(),
        }
    }
}

impl Convert<&AttackerInfo> for api::CombatAttackerInfo {
    fn convert(attacker: &AttackerInfo) -> Self {
        Self {
            object_id: attacker.object_id as i64,
            target_player_id: match &attacker.target {
                AttackTarget::Player(player_id) => player_id.clone(),
                _ => String::new(),
            },
            target_planeswalker_id: match &attacker.target {
                AttackTarget::Planeswalker(object_id) => Some(*object_id as i64),
                _ => None,
            },
        }
    }
}

impl Convert<&BlockerInfo> for api::CombatBlockerInfo {
    fn convert(blocker: &BlockerInfo) -> Self {
        Self {
            object_id: blocker.object_id as i64,
            blocking_id: blocker.blocking as i64,
        }
    }
}

impl Convert<&SpellTarget> for api::SpellTarget {
    fn convert(target: &SpellTarget) -> Self {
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

#[cfg(test)]
mod tests_permanent_colors;
