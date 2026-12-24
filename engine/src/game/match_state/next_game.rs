use crate::deck::loader::{load_deck, load_sideboard};
use crate::engine::actions::pregame::choose_first_player;
use crate::game::state::{GameState, GameStatus, Player};

use super::MatchState;

const NOT_READY_MESSAGE: &str = "the next game needs both decks and the choice of play or draw";

impl MatchState {
    /// The name of the game with this 1-based number.
    pub fn game_name(&self, game_number: usize) -> String {
        format!("{} (game {game_number})", self.name)
    }

    /// The next game, with the same players in the same seats, the decks
    /// they submitted, and the first player the chooser picked. It starts at
    /// the mulligans.
    pub fn next_game(&self, game_id: &str, rng_seed: u64) -> Result<GameState, String> {
        let first_player = self.next_first_player().ok_or(NOT_READY_MESSAGE)?.clone();
        let chooser = self.next_chooser().ok_or(NOT_READY_MESSAGE)?.clone();
        let players = self
            .seats
            .iter()
            .map(|seat| Player {
                bot: seat.bot,
                ..Player::new(seat.player_id.clone(), seat.name.clone())
            })
            .collect();
        let mut state = GameState::new(
            game_id,
            self.game_name(self.games.len() + 1),
            players,
            rng_seed,
        );
        for seat in &self.seats {
            load_deck(&mut state, &seat.player_id, &seat.deck.main_entries())?;
            load_sideboard(&mut state, &seat.player_id, &seat.deck.sideboard_entries())?;
        }
        state.timing.clock = self.clock.clone();
        state.status = GameStatus::ChoosingPlayOrder;
        state.play_order_chooser = Some(chooser.clone());
        choose_first_player(&mut state, &chooser, &first_player).map_err(|e| e.to_string())?;
        Ok(state)
    }
}
