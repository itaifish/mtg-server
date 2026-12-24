use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::deck::format::Format;
use crate::game::card::PlayerId;
use crate::game::state::{GameClock, GameState, GameStatus, Timestamp};

pub use self::deck::{DeckCard, MatchDeck};
pub use self::sideboarding::SIDEBOARDING_TIME_LIMIT;

mod bot_seats;
mod deck;
mod next_game;
mod sideboarding;

pub const NOT_SIDEBOARDING: &str = "the match is not between games";
pub const MATCH_IS_OVER: &str = "the match is over";
pub const NOT_THE_CHOOSER: &str = "only the loser of the last game picks play or draw";
pub const NOT_IN_MATCH: &str = "the player is not in this match";
pub const NO_OPPONENT: &str = "the match has no opponent yet";

/// How many games a match can take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchLength {
    BestOfOne,
    BestOfThree,
}

impl MatchLength {
    pub const fn max_games(self) -> usize {
        match self {
            Self::BestOfOne => 1,
            Self::BestOfThree => 3,
        }
    }

    /// A player who wins more than half of the games wins the match.
    pub const fn wins_needed(self) -> usize {
        self.max_games() / 2 + 1
    }
}

/// CR 103.1: the chooser takes the first turn or lets the opponent take it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayOrDraw {
    Play,
    Draw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchStatus {
    InGame,
    Sideboarding,
    Finished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameResult {
    Won(PlayerId),
    /// CR 104.4a: every player lost at once.
    Drawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchOutcome {
    Won { winner: PlayerId, conceded: bool },
    Drawn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchSeat {
    pub player_id: PlayerId,
    pub name: String,
    /// The cards the player brings to the next game.
    pub deck: MatchDeck,
    /// The deck the player registered for game 1. Every later deck holds the
    /// same cards between main deck and sideboard.
    pub registered: MatchDeck,
    pub deck_submitted: bool,
    /// The server plays this seat.
    #[serde(default, skip_serializing_if = "is_false")]
    pub bot: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl MatchSeat {
    pub fn new(player_id: impl Into<PlayerId>, name: impl Into<String>, deck: MatchDeck) -> Self {
        Self {
            player_id: player_id.into(),
            name: name.into(),
            registered: deck.clone(),
            deck,
            deck_submitted: false,
            bot: false,
        }
    }

    /// A seat the server plays.
    pub fn bot(player_id: impl Into<PlayerId>, name: impl Into<String>, deck: MatchDeck) -> Self {
        Self {
            bot: true,
            ..Self::new(player_id, name, deck)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchGame {
    pub game_id: String,
    /// The player who picked who plays first.
    pub chooser: Option<PlayerId>,
    pub result: Option<GameResult>,
}

impl MatchGame {
    fn new(game_id: impl Into<String>, chooser: Option<PlayerId>) -> Self {
        Self {
            game_id: game_id.into(),
            chooser,
            result: None,
        }
    }
}

/// A match of up to three games between the same two players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchState {
    pub match_id: String,
    pub name: String,
    pub length: MatchLength,
    pub seats: Vec<MatchSeat>,
    /// Never empty: the match is created with its first game.
    pub games: Vec<MatchGame>,
    pub play_or_draw: Option<PlayOrDraw>,
    pub outcome: Option<MatchOutcome>,
    /// The clock every game starts with.
    pub clock: Option<GameClock>,
    /// When sideboarding for the next game runs out. A row saved before
    /// this field existed starts the limit when it is next read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sideboarding_deadline: Option<Timestamp>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MatchError {
    #[error("{0}")]
    Illegal(&'static str),
    #[error("{0}")]
    InvalidDeck(String),
}

impl MatchState {
    pub fn new(
        match_id: impl Into<String>,
        name: impl Into<String>,
        length: MatchLength,
        first_seat: MatchSeat,
        first_game_id: impl Into<String>,
        clock: Option<GameClock>,
    ) -> Self {
        Self {
            match_id: match_id.into(),
            name: name.into(),
            length,
            seats: vec![first_seat],
            games: vec![MatchGame::new(first_game_id, None)],
            play_or_draw: None,
            outcome: None,
            clock,
            sideboarding_deadline: None,
        }
    }

    pub fn status(&self) -> MatchStatus {
        if self.outcome.is_some() {
            MatchStatus::Finished
        } else if self.current_game().result.is_some() {
            MatchStatus::Sideboarding
        } else {
            MatchStatus::InGame
        }
    }

    pub fn current_game(&self) -> &MatchGame {
        self.games.last().expect("a match has at least one game")
    }

    fn current_game_mut(&mut self) -> &mut MatchGame {
        self.games
            .last_mut()
            .expect("a match has at least one game")
    }

    pub fn seat(&self, player_id: &str) -> Option<&MatchSeat> {
        self.seats.iter().find(|seat| seat.player_id == player_id)
    }

    fn seat_mut(&mut self, player_id: &str) -> Result<&mut MatchSeat, MatchError> {
        self.seats
            .iter_mut()
            .find(|seat| seat.player_id == player_id)
            .ok_or(MatchError::Illegal(NOT_IN_MATCH))
    }

    pub fn opponent_of(&self, player_id: &str) -> Option<&PlayerId> {
        self.seats
            .iter()
            .map(|seat| &seat.player_id)
            .find(|id| *id != player_id)
    }

    pub fn add_seat(&mut self, seat: MatchSeat) {
        self.seats.push(seat);
    }

    pub fn wins(&self, player_id: &str) -> usize {
        self.games
            .iter()
            .filter(
                |game| matches!(&game.result, Some(GameResult::Won(winner)) if winner == player_id),
            )
            .count()
    }

    /// Records the result of the current game once it is over. Returns
    /// whether anything changed.
    pub fn record_game(&mut self, game: &GameState) -> bool {
        let current = self.current_game();
        if current.result.is_some()
            || current.game_id != game.game_id
            || game.status != GameStatus::Finished
        {
            return false;
        }
        let survivors: Vec<&PlayerId> = game
            .players
            .iter()
            .filter(|player| !player.has_lost)
            .map(|player| &player.id)
            .collect();
        let result = match survivors.as_slice() {
            [winner] => GameResult::Won((*winner).clone()),
            _ => GameResult::Drawn,
        };
        let current = self.current_game_mut();
        current.chooser = current
            .chooser
            .clone()
            .or_else(|| game.play_order_chooser.clone());
        current.result = Some(result);
        if self.outcome.is_none() {
            self.outcome = self.decided_outcome();
        }
        true
    }

    /// The outcome once a player has enough wins or every game was played.
    fn decided_outcome(&self) -> Option<MatchOutcome> {
        let wins_needed = self.length.wins_needed();
        if let Some(winner) = self
            .seats
            .iter()
            .find(|seat| self.wins(&seat.player_id) >= wins_needed)
        {
            return Some(MatchOutcome::Won {
                winner: winner.player_id.clone(),
                conceded: false,
            });
        }
        if self.games.len() < self.length.max_games() {
            return None;
        }
        let mut leaders: Vec<(usize, &PlayerId)> = self
            .seats
            .iter()
            .map(|seat| (self.wins(&seat.player_id), &seat.player_id))
            .collect();
        leaders.sort_by_key(|(wins, _)| Reverse(*wins));
        match leaders.as_slice() {
            [(first, winner), (second, _), ..] if first > second => Some(MatchOutcome::Won {
                winner: (*winner).clone(),
                conceded: false,
            }),
            _ => Some(MatchOutcome::Drawn),
        }
    }

    /// The player who picks play or draw for the next game: the loser of the
    /// last game. After a drawn game the player who chose for it chooses
    /// again.
    pub fn next_chooser(&self) -> Option<&PlayerId> {
        let current = self.current_game();
        match current.result.as_ref()? {
            GameResult::Won(winner) => self.opponent_of(winner),
            GameResult::Drawn => current.chooser.as_ref(),
        }
    }

    fn require_sideboarding(&self) -> Result<(), MatchError> {
        match self.status() {
            MatchStatus::Sideboarding => Ok(()),
            MatchStatus::Finished => Err(MatchError::Illegal(MATCH_IS_OVER)),
            MatchStatus::InGame => Err(MatchError::Illegal(NOT_SIDEBOARDING)),
        }
    }

    /// Sets the deck a player brings to the next game.
    pub fn submit_deck(
        &mut self,
        player_id: &str,
        deck: MatchDeck,
        format: Format,
    ) -> Result<(), MatchError> {
        self.require_sideboarding()?;
        let seat = self.seat_mut(player_id)?;
        deck.check_swap(&seat.registered, format)
            .map_err(MatchError::InvalidDeck)?;
        seat.deck = deck;
        seat.deck_submitted = true;
        Ok(())
    }

    pub fn choose_play_or_draw(
        &mut self,
        player_id: &str,
        choice: PlayOrDraw,
    ) -> Result<(), MatchError> {
        self.require_sideboarding()?;
        self.seat(player_id)
            .ok_or(MatchError::Illegal(NOT_IN_MATCH))?;
        if self.next_chooser().map(String::as_str) != Some(player_id) {
            return Err(MatchError::Illegal(NOT_THE_CHOOSER));
        }
        self.play_or_draw = Some(choice);
        Ok(())
    }

    /// Who takes the first turn of the next game, once both players have
    /// submitted a deck and the chooser has picked.
    pub fn next_first_player(&self) -> Option<&PlayerId> {
        if self.status() != MatchStatus::Sideboarding
            || !self.seats.iter().all(|seat| seat.deck_submitted)
        {
            return None;
        }
        let chooser = self.next_chooser()?;
        match self.play_or_draw? {
            PlayOrDraw::Play => Some(chooser),
            PlayOrDraw::Draw => self.opponent_of(chooser),
        }
    }

    /// Moves the match on to its next game.
    pub fn begin_game(&mut self, game_id: impl Into<String>) {
        let chooser = self.next_chooser().cloned();
        self.games.push(MatchGame::new(game_id, chooser));
        self.play_or_draw = None;
        self.sideboarding_deadline = None;
        for seat in &mut self.seats {
            seat.deck_submitted = false;
        }
    }

    /// The opponent of a player who concedes wins the match.
    pub fn concede(&mut self, player_id: &str) -> Result<(), MatchError> {
        if self.outcome.is_some() {
            return Err(MatchError::Illegal(MATCH_IS_OVER));
        }
        self.seat(player_id)
            .ok_or(MatchError::Illegal(NOT_IN_MATCH))?;
        let winner = self
            .opponent_of(player_id)
            .ok_or(MatchError::Illegal(NO_OPPONENT))?
            .clone();
        self.outcome = Some(MatchOutcome::Won {
            winner,
            conceded: true,
        });
        Ok(())
    }

    /// CR 104.3a: the player who conceded the match.
    pub fn conceded_by(&self) -> Option<&PlayerId> {
        match self.outcome.as_ref()? {
            MatchOutcome::Won {
                winner,
                conceded: true,
            } => self.opponent_of(winner),
            MatchOutcome::Won { .. } | MatchOutcome::Drawn => None,
        }
    }

    pub fn winner(&self) -> Option<&PlayerId> {
        match self.outcome.as_ref()? {
            MatchOutcome::Won { winner, .. } => Some(winner),
            MatchOutcome::Drawn => None,
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_bot_seats;
#[cfg(test)]
mod tests_concession;
#[cfg(test)]
mod tests_deck;
#[cfg(test)]
mod tests_next_game;
#[cfg(test)]
mod tests_sideboarding;
#[cfg(test)]
mod tests_sideboarding_draw;
