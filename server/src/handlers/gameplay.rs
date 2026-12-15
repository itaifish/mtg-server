use std::sync::Arc;

use mtg_server_sdk::error::{GetGameStateError, GetLegalActionsError, SubmitActionError};
use mtg_server_sdk::model::ActionInput;
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::conversions::{
    ability_index, announced_x, auto_pass_mode, game_state_output, legal_action_info, mode_index,
    object_id, object_ids, pending_decision_info,
};
use crate::engine::actions::{self, combat, pregame, ActionError};
use crate::engine::legal_actions;
use crate::engine::triggers::is_target_decision;
use crate::game::casting::CastRequest;
use crate::game::state::{DecisionAnswer, GameState};
use crate::handler_helpers::{authenticate, authorize_player, get_game, update_game};
use crate::store::{GameStore, StoredGame};

pub async fn get_game_state(
    input: input::GetGameStateInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::GetGameStateOutput, GetGameStateError> {
    let StoredGame { state, tokens, .. } =
        get_game::<GetGameStateError>(&store, &input.game_id).await?;

    let viewer = input
        .player_token
        .as_deref()
        .map(|token| authenticate::<GetGameStateError>(&tokens, token))
        .transpose()?;

    Ok(game_state_output(&state, viewer.map(String::as_str)))
}

/// Runs one action of `player_id` against the game. The caller has already
/// proved that the request comes from that player.
pub(super) fn apply_action(
    state: &mut GameState,
    player_id: &str,
    action: &ActionInput,
    hold_priority: bool,
) -> Result<(), ActionError> {
    match action {
        ActionInput::PassPriority(_) => actions::pass_priority(state, player_id),
        ActionInput::PlayLand(play) => {
            actions::play_land(state, player_id, object_id(play.object_id)?)
        }
        ActionInput::CastSpell(cast) => {
            let payments: Vec<_> = cast.mana_payment.iter().map(Into::into).collect();
            let targets = cast
                .targets
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()?;
            let modes = cast
                .mode_choices
                .as_deref()
                .map(|modes| modes.iter().copied().map(mode_index).collect())
                .transpose()?;
            actions::cast_spell_with(
                state,
                player_id,
                CastRequest {
                    object_id: object_id(cast.object_id)?,
                    payment: Some(payments),
                    targets: Some(targets),
                    modes,
                    x: cast
                        .x
                        .as_ref()
                        .map(|x| announced_x(*x.inner()))
                        .transpose()?,
                    ..Default::default()
                },
            )?;
            // CR 117.3c: the caster gets priority back. Most players pass it
            // at once, so the server does that unless the client asks to hold.
            // A cast that waits on a choice of the caster is not finished.
            let cast_is_finished = state.pending_decision.is_none();
            if !hold_priority && cast_is_finished && state.has_priority(player_id) {
                actions::pass_priority(state, player_id)?;
            }
            Ok(())
        }
        ActionInput::ActivateManaAbility(activate) => actions::activate_mana_ability(
            state,
            player_id,
            object_id(activate.object_id)?,
            ability_index(activate.ability_index)?,
        ),
        ActionInput::ActivateAbility(activate) => {
            let payments: Vec<_> = activate
                .mana_payment
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(Into::into)
                .collect();
            let targets = activate
                .targets
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()?;
            actions::activate_ability(
                state,
                player_id,
                object_id(activate.object_id)?,
                ability_index(activate.ability_index)?,
                targets,
                &payments,
            )?;
            // CR 117.3c: the activator gets priority back unless the
            // client asked to hold it or a cost still needs a decision.
            if !hold_priority && state.pending_decision.is_none() && state.has_priority(player_id) {
                actions::pass_priority(state, player_id)?;
            }
            Ok(())
        }
        ActionInput::DeclareAttackers(declare) => {
            let attackers = declare
                .attackers
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?;
            combat::declare_attackers(state, player_id, attackers)
        }
        ActionInput::DeclareBlockers(declare) => {
            let blockers = declare
                .blockers
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?;
            combat::declare_blockers(state, player_id, blockers)
        }
        ActionInput::ChooseFirstPlayer(choose) => {
            pregame::choose_first_player(state, player_id, &choose.first_player_id)
        }
        ActionInput::Mulligan(_) => pregame::mulligan(state, player_id),
        ActionInput::RevealOpeningHand(reveal) => {
            pregame::reveal_opening_hand_card(state, player_id, object_id(reveal.object_id)?)
        }
        ActionInput::KeepHand(keep) => {
            let cards_to_bottom = object_ids(keep.cards_to_bottom.as_deref().unwrap_or_default())?;
            pregame::keep_hand(state, player_id, &cards_to_bottom)
        }
        ActionInput::Concede(_) => actions::concede(state, player_id),
        ActionInput::SetAutoPass(auto_pass) => {
            let mode = auto_pass_mode(auto_pass, state.turn_number);
            actions::set_auto_pass(state, player_id, mode)
        }
        ActionInput::MakeChoice(choice) => {
            let answer = DecisionAnswer::try_from(choice)?;
            match answer {
                DecisionAnswer::Objects(targets)
                    if state
                        .pending_decision
                        .as_ref()
                        .is_some_and(is_target_decision) =>
                {
                    actions::choose_trigger_targets(state, player_id, targets)
                }
                answer => actions::resolve_choice(state, player_id, answer),
            }
        }
    }
}

/// Starts every rejection caused by a stale `expectedActionCount`. Clients
/// match on it to refresh instead of showing an error.
pub(super) const STALE_STATE_MESSAGE_PREFIX: &str = "stale state";

/// Rejects the request when the client acted on a state older or newer than
/// the stored one.
pub(super) fn check_expected_action_count(
    state: &GameState,
    expected: Option<i32>,
) -> Result<(), ActionError> {
    match expected {
        Some(expected) if u64::try_from(expected).ok() != Some(state.action_count) => {
            Err(ActionError::Illegal(format!(
                "{STALE_STATE_MESSAGE_PREFIX}: the request expected action count {expected}, \
                 and the game is at {}; refresh and try again",
                state.action_count
            )))
        }
        _ => Ok(()),
    }
}

pub async fn submit_action(
    input: input::SubmitActionInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::SubmitActionOutput, SubmitActionError> {
    let hold_priority = input.hold_priority.unwrap_or(false);
    let (action_count, status) =
        update_game::<_, SubmitActionError, _>(&store, &input.game_id, |game| {
            authorize_player::<SubmitActionError>(
                &game.tokens,
                &input.player_id,
                &input.player_token,
            )?;
            check_expected_action_count(&game.state, input.expected_action_count)?;
            apply_action(
                &mut game.state,
                &input.player_id,
                &input.action,
                hold_priority,
            )?;
            Ok((game.state.action_count as i32, game.state.status))
        })
        .await?;

    Ok(output::SubmitActionOutput {
        game_id: input.game_id,
        action_count,
        status: status.into(),
    })
}

pub async fn get_legal_actions(
    input: input::GetLegalActionsInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::GetLegalActionsOutput, GetLegalActionsError> {
    let StoredGame { state, tokens, .. } =
        get_game::<GetLegalActionsError>(&store, &input.game_id).await?;
    authorize_player::<GetLegalActionsError>(&tokens, &input.player_id, &input.player_token)?;

    let actions = legal_actions::for_player(&state, &input.player_id)
        .into_iter()
        .map(|action| legal_action_info(action, &state))
        .collect();

    Ok(output::GetLegalActionsOutput {
        game_id: input.game_id,
        actions,
        action_count: state.action_count as i32,
        pending_decision: state
            .pending_decision
            .as_ref()
            .filter(|decision| decision.player_id == input.player_id)
            .map(|decision| pending_decision_info(&state, decision)),
    })
}
