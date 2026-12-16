use std::time::Duration;

use crate::game::card::PlayerId;
use crate::game::state::Timestamp;

use super::{MatchOutcome, MatchSeat, MatchState, MatchStatus};

/// How long both players get between games to submit a deck and, for the
/// chooser, to pick play or draw.
pub const SIDEBOARDING_TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

impl MatchState {
    /// Starts the time limit when sideboarding begins, with `deadline` as
    /// its end. Once `now` is past the stored deadline and exactly one
    /// player still owes a deck or the play or draw choice, that player
    /// concedes the match.
    pub fn enforce_sideboarding_limit(&mut self, now: Timestamp, deadline: Timestamp) {
        if self.status() != MatchStatus::Sideboarding {
            return;
        }
        let Some(stored_deadline) = self.sideboarding_deadline else {
            self.sideboarding_deadline = Some(deadline);
            return;
        };
        if now <= stored_deadline {
            return;
        }
        if let Some(winner) = self.only_ready_player() {
            tracing::info!(match_id = %self.match_id, %winner, "sideboarding time ran out");
            self.outcome = Some(MatchOutcome::Won {
                winner,
                conceded: true,
            });
        }
    }

    fn only_ready_player(&self) -> Option<PlayerId> {
        let (ready, waiting): (Vec<&MatchSeat>, Vec<&MatchSeat>) = self
            .seats
            .iter()
            .partition(|seat| !self.owes_a_choice(seat));
        match (ready.as_slice(), waiting.as_slice()) {
            ([ready], [_]) => Some(ready.player_id.clone()),
            _ => None,
        }
    }

    fn owes_a_choice(&self, seat: &MatchSeat) -> bool {
        let is_chooser = self.next_chooser() == Some(&seat.player_id);
        !seat.deck_submitted || (is_chooser && self.play_or_draw.is_none())
    }
}
