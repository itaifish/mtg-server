use super::{MatchState, MatchStatus, PlayOrDraw};

/// The choice a bot seat makes when it lost the last game.
const BOT_PLAY_OR_DRAW: PlayOrDraw = PlayOrDraw::Play;

impl MatchState {
    /// Between games, makes the choices of every seat the server plays: the
    /// seat brings its registered deck again, and takes the first turn when
    /// the choice of play or draw is its to make.
    pub fn settle_bot_seats(&mut self) {
        if self.status() != MatchStatus::Sideboarding {
            return;
        }
        for seat in self.seats.iter_mut().filter(|seat| seat.bot) {
            if !seat.deck_submitted {
                seat.deck = seat.registered.clone();
                seat.deck_submitted = true;
            }
        }
        let bot_chooses = self
            .next_chooser()
            .and_then(|chooser| self.seat(chooser))
            .is_some_and(|seat| seat.bot);
        if bot_chooses && self.play_or_draw.is_none() {
            self.play_or_draw = Some(BOT_PLAY_OR_DRAW);
        }
    }
}
