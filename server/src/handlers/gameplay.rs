use std::sync::Arc;
use std::time::SystemTime;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::deck::format::Format;
use mtg_engine::engine::actions::ActionError;
use mtg_engine::engine::legal_actions;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::state::{DecisionAnswer, GameState, GameStatus, Timestamp};
use mtg_engine::replay::has_started;
use mtg_server_sdk::error::{
    GetGameStateError, GetLegalActionsError, IllegalActionError, SubmitActionError,
};
use mtg_server_sdk::model::{ActionInput, GameClockInfo, PlayerClockInfo};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::bot::{BotDrivers, BotGame};
use crate::conversions::{
    ability_index, announced_x, auto_pass_mode, cast_way, game_state_output_for_format,
    legal_action_info_for, mode_index, object_id, object_ids, pending_decision_info, Convert,
    ConvertInto, TryConvert, TryConvertInto,
};
use crate::handler_helpers::{
    authenticate, authorize_player, get_game, mutate_game, Commit, NotFound, ServerErr,
};
use crate::store::{GameStore, StoredGame};

pub(super) const OUT_OF_TIME_MESSAGE: &str = "the game ended because a player ran out of time";
pub(super) const SUBMITTER_OUT_OF_TIME_MESSAGE: &str =
    "you lost the game because you ran out of time";
const OPTIONAL_COST_INDEX: &str = "optional cost index";

/// The only place the gameplay handlers read the wall clock. The engine
/// gets the value as an argument.
fn wall_clock() -> Timestamp {
    Timestamp::from(SystemTime::now())
}

/// CR 104.3a: a player whose time ran out by `now` loses as if that player
/// had conceded. Returns the loss for the action log.
pub(crate) fn lose_on_time(
    state: &mut GameState,
    now: Timestamp,
) -> Result<Option<LoggedAction>, ActionError> {
    let Some(loser) = state.out_of_time(now).cloned() else {
        return Ok(None);
    };
    let loss = LoggedAction::at(loser, GameAction::LoseOnTime, now);
    loss.apply(state)?;
    Ok(Some(loss))
}

/// Reads the game. A player whose time ran out loses first, and the loss is
/// saved, so every later request sees the same finished game.
async fn read_game<E>(store: &GameStore, game_id: &str, now: Timestamp) -> Result<StoredGame, E>
where
    E: From<NotFound> + From<ServerErr>,
{
    let game = get_game::<E>(store, game_id).await?;
    if game.state.out_of_time(now).is_none() {
        return Ok(game);
    }
    mutate_game::<_, E, _>(store, game_id, |game| {
        let loss = lose_on_time(&mut game.state, now).map_err(|error| {
            tracing::error!(%error, game_id, "the loss on time was refused");
            E::from(ServerErr::Internal)
        })?;
        // Another request can save the loss first. Then nothing is left to
        // log, and the save only repeats the stored state.
        let commit = loss.map_or(Commit::Save, |loss| Commit::SaveAction(Box::new(loss)));
        Ok((game.clone(), commit))
    })
    .await
}

/// Whether the client already holds this state. Before the game starts,
/// players join and ready up without a change to the action count, so only a
/// started game can be unmodified.
pub(super) fn is_known(state: &GameState, known_action_count: Option<i32>) -> bool {
    has_started(state.status)
        && known_action_count.and_then(|known| u64::try_from(known).ok())
            == Some(state.action_count)
}

/// The response for a client that already holds this state. The model
/// requires the scalar members, and the lists stay empty.
pub(super) fn unmodified_state(state: &GameState, format: Format) -> output::GetGameStateOutput {
    output::GetGameStateOutput {
        game_id: state.game_id.clone(),
        format: format.convert_into(),
        status: state.status.convert_into(),
        players: vec![],
        turn_number: state.turn_number as i32,
        action_count: state.action_count as i32,
        priority_player_id: None,
        active_player_id: None,
        play_order_chooser_id: None,
        battlefield: None,
        hand: None,
        graveyards: None,
        exile: None,
        command: None,
        stack: None,
        phase: state.phase.convert_into(),
        lands_played_this_turn: state.lands_played_this_turn as i32,
        combat: None,
        pending_decision: None,
        awaiting_decision: None,
        recent_events: vec![],
        not_modified: Some(true),
        auto_pass: None,
        clock: None,
    }
}

pub(super) fn clock_info(state: &GameState, now: Timestamp) -> Option<GameClockInfo> {
    let reading = state.clock_reading(now)?;
    Some(GameClockInfo {
        players: reading
            .remaining_millis
            .into_iter()
            .map(|(player_id, remaining)| PlayerClockInfo {
                player_id,
                remaining_millis: i64::try_from(remaining).unwrap_or(i64::MAX),
            })
            .collect(),
        running_player_id: reading.running,
        timed_out_player_id: reading.timed_out,
    })
}

/// The view of the game for one caller at `now`.
pub(super) fn game_state_view(
    game: &StoredGame,
    viewer: Option<&str>,
    known_action_count: Option<i32>,
    now: Timestamp,
) -> output::GetGameStateOutput {
    if is_known(&game.state, known_action_count) {
        let mut view = unmodified_state(&game.state, game.format);
        view.clock = clock_info(&game.state, now);
        return view;
    }
    let mut view = game_state_output_for_format(&game.state, viewer, game.format);
    view.clock = clock_info(&game.state, now);
    view
}

pub async fn get_game_state(
    input: input::GetGameStateInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(bots): Extension<Arc<BotDrivers>>,
) -> Result<output::GetGameStateOutput, GetGameStateError> {
    let now = wall_clock();
    let game = read_game::<GetGameStateError>(&store, &input.game_id, now).await?;
    if let Some(game) = BotGame::of(&game.state) {
        bots.kick(&store, game);
    }

    let viewer = input
        .player_token
        .as_deref()
        .map(|token| authenticate::<GetGameStateError>(&game.tokens, token))
        .transpose()?;

    Ok(game_state_view(
        &game,
        viewer.map(String::as_str),
        input.known_action_count,
        now,
    ))
}

/// What a request to act did to the game. Every outcome changed the game
/// and goes to the log.
pub(super) enum Submission {
    Applied(LoggedAction),
    /// A player had no time left and lost. The requested action was not
    /// applied, because the game ended or because that player sent it.
    OutOfTime(LoggedAction),
    /// CR 104.3a, 800.4a: another player had no time left and left the game,
    /// which goes on. The requested action still waits to be applied.
    OtherPlayerOutOfTime(LoggedAction),
}

impl Submission {
    fn into_logged(self) -> LoggedAction {
        match self {
            Self::Applied(logged)
            | Self::OutOfTime(logged)
            | Self::OtherPlayerOutOfTime(logged) => logged,
        }
    }
}

/// Runs one action of `player_id` against the game at `now`. The caller has
/// already proved that the request comes from that player.
pub(super) fn submit(
    state: &mut GameState,
    player_id: &str,
    action: &ActionInput,
    hold_priority: bool,
    now: Timestamp,
) -> Result<Submission, ActionError> {
    if let Some(loss) = lose_on_time(state, now)? {
        let refused = state.status == GameStatus::Finished || loss.player_id == player_id;
        return Ok(if refused {
            Submission::OutOfTime(loss)
        } else {
            Submission::OtherPlayerOutOfTime(loss)
        });
    }
    let logged = LoggedAction::at(player_id, game_action(state, action, hold_priority)?, now);
    logged.apply(state)?;
    Ok(Submission::Applied(logged))
}

/// Runs one action with no time, which leaves the clock as it is.
#[cfg(test)]
pub(super) fn apply_action(
    state: &mut GameState,
    player_id: &str,
    action: &ActionInput,
    hold_priority: bool,
) -> Result<GameAction, ActionError> {
    let logged = LoggedAction::new(player_id, game_action(state, action, hold_priority)?);
    logged.apply(state)?;
    Ok(logged.action.action)
}

fn optional_cost_index(raw: i32) -> Result<u32, ActionError> {
    u32::try_from(raw).map_err(|_| {
        ActionError::Illegal(format!("{OPTIONAL_COST_INDEX} {raw} must not be negative"))
    })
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
            let payments: Vec<_> = cast
                .mana_payment
                .iter()
                .map(ConvertInto::convert_into)
                .collect();
            let targets = cast
                .targets
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(TryConvertInto::try_convert_into)
                .collect::<Result<Vec<_>, _>>()?;
            let modes = cast
                .mode_choices
                .as_deref()
                .map(|modes| modes.iter().copied().map(mode_index).collect())
                .transpose()?;
            let optional_costs = cast
                .optional_costs
                .as_deref()
                .map(|costs| costs.iter().copied().map(optional_cost_index).collect())
                .transpose()?;
            let object_id = object_id(cast.object_id)?;
            let way = cast
                .cast_way
                .as_ref()
                .map(|way| cast_way(state, object_id, way))
                .transpose()?;
            GameAction::CastSpell {
                request: Box::new(CastRequest {
                    object_id,
                    payment: Some(payments),
                    targets: Some(targets),
                    modes,
                    way,
                    optional_costs,
                    x: cast
                        .x
                        .as_ref()
                        .map(|x| announced_x(*x.inner()))
                        .transpose()?,
                    ..Default::default()
                }),
                hold_priority,
            }
        }
        ActionInput::ActivateManaAbility(activate) => GameAction::ActivateManaAbility {
            object_id: object_id(activate.object_id)?,
            ability_index: ability_index(activate.ability_index)?,
            chosen_permanent: activate.chosen_permanent.map(object_id).transpose()?,
            paying_for: activate.paying_for.map(object_id).transpose()?,
        },
        ActionInput::ActivateAbility(activate) => GameAction::ActivateAbility {
            object_id: object_id(activate.object_id)?,
            ability_index: ability_index(activate.ability_index)?,
            targets: activate
                .targets
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(TryConvertInto::try_convert_into)
                .collect::<Result<Vec<_>, _>>()?,
            payment: activate
                .mana_payment
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(ConvertInto::convert_into)
                .collect(),
            hold_priority,
        },
        ActionInput::DeclareAttackers(declare) => GameAction::DeclareAttackers {
            attackers: declare
                .attackers
                .iter()
                .map(TryConvertInto::try_convert_into)
                .collect::<Result<_, _>>()?,
        },
        ActionInput::DeclareBlockers(declare) => GameAction::DeclareBlockers {
            blockers: declare
                .blockers
                .iter()
                .map(TryConvertInto::try_convert_into)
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
            mode: auto_pass_mode(auto_pass, state),
        },
        ActionInput::MakeChoice(choice) => GameAction::MakeChoice {
            answer: DecisionAnswer::try_convert(choice)?,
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
    Extension(bots): Extension<Arc<BotDrivers>>,
) -> Result<output::SubmitActionOutput, SubmitActionError> {
    let hold_priority = input.hold_priority.unwrap_or(false);
    let now = wall_clock();
    // Each pass saves one loss on time or the requested action. Every loss
    // removes a player, so the loop ends. After a loss, the request expects
    // the game as that loss left it.
    let mut expected = input.expected_action_count;
    let mut bot_game = None;
    loop {
        let outcome = mutate_game::<_, SubmitActionError, _>(&store, &input.game_id, |game| {
            authorize_player::<SubmitActionError>(
                &game.tokens,
                &input.player_id,
                &input.player_token,
            )?;
            if game.state.out_of_time(now).is_none() {
                check_expected_action_count(&game.state, expected)
                    .map_err(SubmitActionError::convert)?;
            }
            let submission = submit(
                &mut game.state,
                &input.player_id,
                &input.action,
                hold_priority,
                now,
            )
            .map_err(SubmitActionError::convert)?;
            let outcome = match &submission {
                Submission::Applied(_) => {
                    Outcome::Applied(game.state.action_count as i32, game.state.status)
                }
                Submission::OutOfTime(_) if game.state.status == GameStatus::Finished => {
                    Outcome::Refused(OUT_OF_TIME_MESSAGE)
                }
                Submission::OutOfTime(_) => Outcome::Refused(SUBMITTER_OUT_OF_TIME_MESSAGE),
                Submission::OtherPlayerOutOfTime(_) => {
                    Outcome::Retry(game.state.action_count as i32)
                }
            };
            bot_game = BotGame::of(&game.state);
            Ok((
                outcome,
                Commit::SaveAction(Box::new(submission.into_logged())),
            ))
        })
        .await?;
        if let Some(game) = bot_game.take() {
            bots.kick(&store, game);
        }
        match outcome {
            Outcome::Applied(action_count, status) => {
                return Ok(output::SubmitActionOutput {
                    game_id: input.game_id,
                    action_count,
                    status: status.convert_into(),
                });
            }
            Outcome::Refused(message) => {
                return Err(SubmitActionError::IllegalActionError(IllegalActionError {
                    message: message.into(),
                }));
            }
            Outcome::Retry(action_count) => {
                expected = expected.map(|_| action_count);
            }
        }
    }
}

/// What one pass of `submit_action` saved.
enum Outcome {
    Applied(i32, GameStatus),
    Refused(&'static str),
    /// Another player lost on time, and the game is at this action count.
    Retry(i32),
}

/// The legal actions of `player_id`, or the short answer for a client that
/// already holds them.
pub(super) fn legal_actions_view(
    state: &GameState,
    player_id: &str,
    known_action_count: Option<i32>,
) -> output::GetLegalActionsOutput {
    let known = is_known(state, known_action_count);
    let actions = if known {
        vec![]
    } else {
        legal_actions::for_player(state, player_id)
            .into_iter()
            .map(|action| legal_action_info_for(action, state, player_id))
            .collect()
    };
    output::GetLegalActionsOutput {
        game_id: state.game_id.clone(),
        actions,
        action_count: state.action_count as i32,
        pending_decision: state
            .pending_decision
            .as_ref()
            .filter(|decision| !known && decision.player_id == player_id)
            .map(|decision| pending_decision_info(state, decision)),
        not_modified: known.then_some(true),
    }
}

pub async fn get_legal_actions(
    input: input::GetLegalActionsInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(bots): Extension<Arc<BotDrivers>>,
) -> Result<output::GetLegalActionsOutput, GetLegalActionsError> {
    let StoredGame { state, tokens, .. } =
        read_game::<GetLegalActionsError>(&store, &input.game_id, wall_clock()).await?;
    authorize_player::<GetLegalActionsError>(&tokens, &input.player_id, &input.player_token)?;
    if let Some(game) = BotGame::of(&state) {
        bots.kick(&store, game);
    }

    Ok(legal_actions_view(
        &state,
        &input.player_id,
        input.known_action_count,
    ))
}

#[cfg(test)]
#[path = "tests_cast_optional_costs.rs"]
mod tests_cast_optional_costs;
#[cfg(test)]
#[path = "tests_optional_costs_caster.rs"]
mod tests_optional_costs_caster;
