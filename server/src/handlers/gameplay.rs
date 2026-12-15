use std::sync::Arc;

use mtg_server_sdk::error::{GetGameStateError, GetLegalActionsError, SubmitActionError};
use mtg_server_sdk::model::ActionInput;
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::conversions::{
    ability_index, announced_x, auto_pass_mode, game_state_output_for_format, legal_action_info,
    mode_index, object_id, object_ids, pending_decision_info,
};
use crate::engine::actions::ActionError;
use crate::engine::legal_actions;
use crate::game::casting::CastRequest;
use crate::game::state::{DecisionAnswer, GameState};
use crate::handler_helpers::{authenticate, authorize_player, get_game, mutate_game, Commit};
use crate::store::action::{GameAction, LoggedAction};
use crate::store::{GameStore, StoredGame};

pub async fn get_game_state(
    input: input::GetGameStateInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::GetGameStateOutput, GetGameStateError> {
    let StoredGame {
        state,
        tokens,
        format,
        ..
    } = get_game::<GetGameStateError>(&store, &input.game_id).await?;

    let viewer = input
        .player_token
        .as_deref()
        .map(|token| authenticate::<GetGameStateError>(&tokens, token))
        .transpose()?;

    Ok(game_state_output_for_format(
        &state,
        viewer.map(String::as_str),
        format,
    ))
}

/// Runs one action of `player_id` against the game and returns it as the
/// log stores it. The caller has already proved that the request comes from
/// that player.
pub(super) fn apply_action(
    state: &mut GameState,
    player_id: &str,
    action: &ActionInput,
    hold_priority: bool,
) -> Result<GameAction, ActionError> {
    let action = game_action(state, action, hold_priority)?;
    action.apply(state, player_id)?;
    Ok(action)
}

/// The request as the action that the engine applies and the log stores.
fn game_action(
    state: &GameState,
    action: &ActionInput,
    hold_priority: bool,
) -> Result<GameAction, ActionError> {
    Ok(match action {
        ActionInput::PassPriority(_) => GameAction::PassPriority,
        ActionInput::PlayLand(play) => GameAction::PlayLand {
            object_id: object_id(play.object_id)?,
        },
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
            GameAction::CastSpell {
                request: CastRequest {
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
                hold_priority,
            }
        }
        ActionInput::ActivateManaAbility(activate) => GameAction::ActivateManaAbility {
            object_id: object_id(activate.object_id)?,
            ability_index: ability_index(activate.ability_index)?,
        },
        ActionInput::ActivateAbility(activate) => GameAction::ActivateAbility {
            object_id: object_id(activate.object_id)?,
            ability_index: ability_index(activate.ability_index)?,
            targets: activate
                .targets
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<Vec<_>, _>>()?,
            payment: activate
                .mana_payment
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(Into::into)
                .collect(),
            hold_priority,
        },
        ActionInput::DeclareAttackers(declare) => GameAction::DeclareAttackers {
            attackers: declare
                .attackers
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        },
        ActionInput::DeclareBlockers(declare) => GameAction::DeclareBlockers {
            blockers: declare
                .blockers
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
        },
        ActionInput::ChooseFirstPlayer(choose) => GameAction::ChooseFirstPlayer {
            first_player_id: choose.first_player_id.clone(),
        },
        ActionInput::Mulligan(_) => GameAction::Mulligan,
        ActionInput::RevealOpeningHand(reveal) => GameAction::RevealOpeningHand {
            object_id: object_id(reveal.object_id)?,
        },
        ActionInput::KeepHand(keep) => GameAction::KeepHand {
            cards_to_bottom: object_ids(keep.cards_to_bottom.as_deref().unwrap_or_default())?,
        },
        ActionInput::Concede(_) => GameAction::Concede,
        ActionInput::SetAutoPass(auto_pass) => GameAction::SetAutoPass {
            mode: auto_pass_mode(auto_pass, state.turn_number),
        },
        ActionInput::MakeChoice(choice) => GameAction::MakeChoice {
            answer: DecisionAnswer::try_from(choice)?,
        },
    })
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
        mutate_game::<_, SubmitActionError, _>(&store, &input.game_id, |game| {
            authorize_player::<SubmitActionError>(
                &game.tokens,
                &input.player_id,
                &input.player_token,
            )?;
            check_expected_action_count(&game.state, input.expected_action_count)?;
            let action = apply_action(
                &mut game.state,
                &input.player_id,
                &input.action,
                hold_priority,
            )?;
            Ok((
                (game.state.action_count as i32, game.state.status),
                Commit::SaveAction(Box::new(LoggedAction::new(
                    input.player_id.as_str(),
                    action,
                ))),
            ))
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
