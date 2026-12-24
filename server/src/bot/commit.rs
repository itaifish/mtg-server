use std::time::SystemTime;

use mtg_engine::action::{GameAction, LoggedAction};
use mtg_engine::engine::actions::ActionError;
use mtg_engine::game::state::Timestamp;

use super::seat::Decision;
use crate::handler_helpers::{mutate_game, Commit, NotFound, ServerErr};
use crate::handlers::lose_on_time;
use crate::store::GameStore;

const GAME_GONE_MESSAGE: &str = "the game is gone";
const STORE_FAILED_MESSAGE: &str = "the store failed";
/// The member of a stored action that names its kind.
const ACTION_KIND_MEMBER: &str = "type";

/// Why an action of the bot was not saved.
enum DriveError {
    /// The game changed after the bot decided. The bot decides again.
    Stale,
    Refused(ActionError),
    Gone,
    Store,
}

impl From<NotFound> for DriveError {
    fn from(_: NotFound) -> Self {
        Self::Gone
    }
}

impl From<ServerErr> for DriveError {
    fn from(_: ServerErr) -> Self {
        Self::Store
    }
}

/// What one save of the bot wrote.
enum Saved {
    /// The action, which left the game at this action count.
    Action(u64),
    /// CR 104.3a: a player had no time left and lost. The action was not
    /// applied.
    TimeLoss,
}

/// What became of a decision.
pub(super) enum Outcome {
    /// Every action was saved.
    Accepted,
    /// The game changed before every action was saved.
    Stale,
    Refused,
}

/// Saves the actions of `decision` in order, each as a person's action is
/// saved: the clock is charged, and the action goes to the game's log. The
/// first action must find the game at action count `expected`.
pub(super) async fn commit(
    store: &GameStore,
    game_id: &str,
    bot_id: &str,
    mut expected: u64,
    decision: &Decision,
) -> Result<Outcome, anyhow::Error> {
    for action in &decision.actions {
        let now = Timestamp::from(SystemTime::now());
        let saved = mutate_game::<_, DriveError, _>(store, game_id, |game| {
            if game.state.action_count != expected {
                return Err(DriveError::Stale);
            }
            if let Some(loss) = lose_on_time(&mut game.state, now).map_err(DriveError::Refused)? {
                return Ok((Saved::TimeLoss, Commit::SaveAction(Box::new(loss))));
            }
            let logged = LoggedAction::at(bot_id, action.clone(), now);
            logged.apply(&mut game.state).map_err(DriveError::Refused)?;
            Ok((
                Saved::Action(game.state.action_count),
                Commit::SaveAction(Box::new(logged)),
            ))
        })
        .await;
        match saved {
            Ok(Saved::Action(action_count)) => expected = action_count,
            Ok(Saved::TimeLoss) | Err(DriveError::Stale) => return Ok(Outcome::Stale),
            Err(DriveError::Refused(error)) => {
                tracing::error!(
                    game_id,
                    source = ?decision.source,
                    action = %action_kind(action),
                    %error,
                    "the engine refused an action of the bot"
                );
                return Ok(Outcome::Refused);
            }
            Err(DriveError::Gone) => anyhow::bail!(GAME_GONE_MESSAGE),
            Err(DriveError::Store) => anyhow::bail!(STORE_FAILED_MESSAGE),
        }
    }
    Ok(Outcome::Accepted)
}

/// The kind of the action as the log stores it, without its arguments, which
/// can name cards in the bot's hand.
fn action_kind(action: &GameAction) -> String {
    serde_json::to_value(action)
        .ok()
        .and_then(|value| {
            value
                .get(ACTION_KIND_MEMBER)
                .and_then(|kind| kind.as_str().map(str::to_owned))
        })
        .unwrap_or_default()
}
