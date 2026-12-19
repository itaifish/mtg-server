use std::time::Duration;

use crate::game::state::Timestamp;

use super::{MatchOutcome, MatchSeat, MatchState, MatchStatus};

/// How long both players get between games to submit a deck and, for the
/// chooser, to pick play or draw.
pub const SIDEBOARDING_TIME_LIMIT: Duration = Duration::from_secs(10 * 60);

impl MatchState {
    /// Starts the time limit when sideboarding begins, with `deadline` as
    /// its end. Once `now` is past the stored deadline, the match ends:
    /// - A player who still owes a deck or the play or draw choice concedes
    ///   to an opponent who owes nothing.
    /// - When every player still owes one, the match is a draw.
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
        if let Some(outcome) = self.outcome_out_of_time() {
            tracing::info!(match_id = %self.match_id, ?outcome, "sideboarding time ran out");
            self.outcome = Some(outcome);
        }
    }

    /// The deadline of the sideboarding that is running, if its limit has
    /// started.
    pub fn running_sideboarding_deadline(&self) -> Option<Timestamp> {
        self.sideboarding_deadline
            .filter(|_| self.status() == MatchStatus::Sideboarding)
    }

    fn outcome_out_of_time(&self) -> Option<MatchOutcome> {
        let (ready, waiting): (Vec<&MatchSeat>, Vec<&MatchSeat>) = self
            .seats
            .iter()
            .partition(|seat| !self.owes_a_choice(seat));
        match (ready.as_slice(), waiting.as_slice()) {
            ([ready], [_]) => Some(MatchOutcome::Won {
                winner: ready.player_id.clone(),
                conceded: true,
            }),
            ([], [_, ..]) => Some(MatchOutcome::Drawn),
            _ => None,
        }
    }

    fn owes_a_choice(&self, seat: &MatchSeat) -> bool {
        let is_chooser = self.next_chooser() == Some(&seat.player_id);
        !seat.deck_submitted || (is_chooser && self.play_or_draw.is_none())
    }
}
