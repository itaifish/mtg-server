use std::fmt::Display;
use std::sync::Arc;
use std::time::SystemTime;

use mtg_server_sdk::error::{
    ChoosePlayOrDrawError, ConcedeMatchError, GetMatchError, SubmitMatchDeckError,
};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};
use uuid::Uuid;

use crate::game::match_state::{
    MatchError, MatchLength, MatchSeat, MatchState, MatchStatus, PlayOrDraw,
};
use crate::game::state::{GameState, GameStatus, Timestamp};
use crate::game_seed::GameSeed;
use crate::handler_helpers::{
    authorize_player, get_game, mutate_game, Commit, NotFound, ServerErr,
};
use crate::player_tokens::PlayerTokens;
use crate::store::action::{GameAction, LoggedAction};
use crate::store::matches::StoredMatch;
use crate::store::{GameStore, StoredGame, WriteOutcome};

use self::view::{match_view, requested_deck};

mod errors;
pub(crate) mod view;

/// Each attempt loses only to a write from another server, as in
/// `mutate_game`.
const MAX_WRITE_ATTEMPTS: usize = 5;

fn match_not_found(match_id: &str) -> NotFound {
    NotFound(format!("match {match_id} not found"))
}

fn no_match_for_game(game_id: &str) -> NotFound {
    NotFound(format!("game {game_id} is not part of a match"))
}

fn server_error<E: From<ServerErr>>(error: impl Display) -> E {
    tracing::error!(%error, "match error");
    E::from(ServerErr)
}

/// What a request changes in the match.
pub(crate) enum MatchChange {
    /// The match moves on to its next game, which is saved with it.
    NextGame(Box<StoredGame>),
    Save,
    Unchanged,
}

/// Starts the next game once both decks and the play or draw choice are
/// in. Otherwise the match is saved only if it changed since `before`.
pub(crate) fn settle(
    stored: &mut StoredMatch,
    before: &MatchState,
    rng_seed: u64,
) -> Result<MatchChange, String> {
    if stored.state.next_first_player().is_some() {
        let game_id = Uuid::new_v4().to_string();
        let mut state = stored.state.next_game(&game_id, rng_seed)?;
        state.touch_lobby(Timestamp::from(SystemTime::now()));
        stored.state.begin_game(game_id);
        let game = StoredGame::new(state, stored.tokens.clone(), stored.format);
        return Ok(MatchChange::NextGame(Box::new(game)));
    }
    if stored.state == *before {
        Ok(MatchChange::Unchanged)
    } else {
        Ok(MatchChange::Save)
    }
}

/// Reads the match, runs `change` on it, settles it against its current
/// game, and writes the result. A write from another server in between
/// makes this read everything again, like `mutate_game`.
async fn mutate_match<T, E, F>(
    store: &GameStore,
    stored_match: Option<StoredMatch>,
    match_id: &str,
    game_seed: &GameSeed,
    mut change: F,
) -> Result<(T, StoredMatch), E>
where
    E: From<NotFound> + From<ServerErr>,
    F: FnMut(&mut StoredMatch) -> Result<T, E>,
{
    let _guard = store.lock(match_id).await;
    let mut first_read = stored_match;
    for _ in 0..MAX_WRITE_ATTEMPTS {
        let read = match first_read.take() {
            Some(stored) => Some(stored),
            None => store.get_match(match_id).await.map_err(server_error::<E>)?,
        };
        let mut stored = read.ok_or_else(|| E::from(match_not_found(match_id)))?;
        let before = stored.state.clone();
        let current_game_id = stored.state.current_game().game_id.clone();
        let current_game = get_game::<E>(store, &current_game_id).await?;
        stored.state.record_game(&current_game.state);
        let value = change(&mut stored)?;
        let settled =
            settle(&mut stored, &before, game_seed.next_seed()).map_err(server_error::<E>)?;
        let outcome = match &settled {
            MatchChange::NextGame(game) => store.save_match_with_game(&stored, game).await,
            MatchChange::Save => store.save_match(&stored).await,
            MatchChange::Unchanged => return Ok((value, stored)),
        }
        .map_err(server_error::<E>)?;
        if outcome == WriteOutcome::Written {
            stored.version += 1;
            if let MatchChange::NextGame(game) = settled {
                tracing::info!(match_id, game_id = %game.state.game_id, "next game of the match started");
            }
            return Ok((value, stored));
        }
        tracing::info!(match_id, "match changed during the request, retrying");
    }
    tracing::error!(
        match_id,
        MAX_WRITE_ATTEMPTS,
        "match kept changing during the request"
    );
    Err(E::from(ServerErr))
}

/// Creates a match whose first game is `game`, with the deck its creator
/// registered.
pub(crate) fn new_match(game: &StoredGame, length: MatchLength, seat: MatchSeat) -> StoredMatch {
    let state = MatchState::new(
        Uuid::new_v4().to_string(),
        game.state.name.clone(),
        length,
        seat,
        game.state.game_id.clone(),
        game.state.timing.clock.clone(),
    );
    StoredMatch::new(state, game.tokens.clone(), game.format)
}

/// Updates the seats of the match a lobby game belongs to after a player
/// joined or left it. `seat` is the player who joined. Returns the match id,
/// or `None` when the game stands alone.
pub(crate) async fn sync_lobby_seats(
    store: &GameStore,
    game_id: &str,
    tokens: &PlayerTokens,
    seated: &[String],
    joined: Option<MatchSeat>,
) -> Result<Option<String>, anyhow::Error> {
    for _ in 0..MAX_WRITE_ATTEMPTS {
        let Some(mut stored) = store.match_for_game(game_id).await? else {
            return Ok(None);
        };
        stored
            .state
            .seats
            .retain(|seat| seated.contains(&seat.player_id));
        if let Some(seat) = joined.clone() {
            stored.state.add_seat(seat);
        }
        stored.tokens = tokens.clone();
        if store.save_match(&stored).await? == WriteOutcome::Written {
            return Ok(Some(stored.state.match_id));
        }
    }
    anyhow::bail!("match of game {game_id} kept changing")
}

pub async fn get_match(
    input: input::GetMatchInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(game_seed): Extension<GameSeed>,
) -> Result<output::GetMatchOutput, GetMatchError> {
    let found = store
        .match_for_game(&input.game_id)
        .await
        .map_err(server_error::<GetMatchError>)?
        .ok_or_else(|| GetMatchError::from(no_match_for_game(&input.game_id)))?;
    let match_id = found.state.match_id.clone();
    let ((), stored) =
        mutate_match::<_, GetMatchError, _>(&store, Some(found), &match_id, &game_seed, |_| Ok(()))
            .await?;
    let viewer = input
        .player_token
        .as_deref()
        .and_then(|token| stored.tokens.player_for(token))
        .map(String::as_str);
    let view = match_view(&stored.state, viewer).map_err(server_error::<GetMatchError>)?;
    Ok(output::GetMatchOutput { r#match: view })
}

pub async fn submit_match_deck(
    input: input::SubmitMatchDeckInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(game_seed): Extension<GameSeed>,
) -> Result<output::SubmitMatchDeckOutput, SubmitMatchDeckError> {
    let deck = requested_deck(input.decklist.inner(), input.sideboard.inner())
        .map_err(|message| SubmitMatchDeckError::from(MatchError::InvalidDeck(message)))?;
    let ((), stored) = mutate_match::<_, SubmitMatchDeckError, _>(
        &store,
        None,
        &input.match_id,
        &game_seed,
        |stored| {
            authorize_player::<SubmitMatchDeckError>(
                &stored.tokens,
                &input.player_id,
                &input.player_token,
            )?;
            let format = stored.format;
            stored
                .state
                .submit_deck(&input.player_id, deck.clone(), format)
                .map_err(SubmitMatchDeckError::from)
        },
    )
    .await?;
    tracing::info!(match_id = %input.match_id, player_id = %input.player_id, "match deck submitted");
    let view = match_view(&stored.state, Some(&input.player_id))
        .map_err(server_error::<SubmitMatchDeckError>)?;
    Ok(output::SubmitMatchDeckOutput { r#match: view })
}

pub async fn choose_play_or_draw(
    input: input::ChoosePlayOrDrawInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(game_seed): Extension<GameSeed>,
) -> Result<output::ChoosePlayOrDrawOutput, ChoosePlayOrDrawError> {
    let choice = PlayOrDraw::from(&input.choice);
    let ((), stored) = mutate_match::<_, ChoosePlayOrDrawError, _>(
        &store,
        None,
        &input.match_id,
        &game_seed,
        |stored| {
            authorize_player::<ChoosePlayOrDrawError>(
                &stored.tokens,
                &input.player_id,
                &input.player_token,
            )?;
            stored
                .state
                .choose_play_or_draw(&input.player_id, choice)
                .map_err(ChoosePlayOrDrawError::from)
        },
    )
    .await?;
    tracing::info!(match_id = %input.match_id, player_id = %input.player_id, ?choice, "play or draw chosen");
    let view = match_view(&stored.state, Some(&input.player_id))
        .map_err(server_error::<ChoosePlayOrDrawError>)?;
    Ok(output::ChoosePlayOrDrawOutput { r#match: view })
}

/// Whether the player still plays in `game`, so that conceding the match
/// also concedes that game.
fn plays_in(game: &GameState, player_id: &str) -> bool {
    game.status != GameStatus::Finished
        && game
            .get_player(player_id)
            .is_some_and(|player| !player.has_lost)
}

pub async fn concede_match(
    input: input::ConcedeMatchInput,
    Extension(store): Extension<Arc<GameStore>>,
    Extension(game_seed): Extension<GameSeed>,
) -> Result<output::ConcedeMatchOutput, ConcedeMatchError> {
    let found = store
        .get_match(&input.match_id)
        .await
        .map_err(server_error::<ConcedeMatchError>)?
        .ok_or_else(|| ConcedeMatchError::from(match_not_found(&input.match_id)))?;
    authorize_player::<ConcedeMatchError>(&found.tokens, &input.player_id, &input.player_token)?;
    found.state.clone().concede(&input.player_id)?;

    let game_id = found.state.current_game().game_id.clone();
    let now = Timestamp::from(SystemTime::now());
    mutate_game::<_, ConcedeMatchError, _>(&store, &game_id, |game| {
        if !plays_in(&game.state, &input.player_id) {
            return Ok(((), Commit::Save));
        }
        let concession = LoggedAction::at(input.player_id.clone(), GameAction::Concede, now);
        concession
            .apply(&mut game.state)
            .map_err(server_error::<ConcedeMatchError>)?;
        Ok(((), Commit::SaveAction(Box::new(concession))))
    })
    .await?;

    let ((), stored) = mutate_match::<_, ConcedeMatchError, _>(
        &store,
        None,
        &input.match_id,
        &game_seed,
        |stored| {
            if stored.state.status() == MatchStatus::Finished {
                return Ok(());
            }
            stored
                .state
                .concede(&input.player_id)
                .map_err(ConcedeMatchError::from)
        },
    )
    .await?;
    tracing::info!(match_id = %input.match_id, player_id = %input.player_id, "match conceded");
    let view = match_view(&stored.state, Some(&input.player_id))
        .map_err(server_error::<ConcedeMatchError>)?;
    Ok(output::ConcedeMatchOutput { r#match: view })
}

#[cfg(test)]
mod tests_settle;
#[cfg(test)]
mod tests_view;
