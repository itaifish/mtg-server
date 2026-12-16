use thiserror::Error;
use tokio_postgres::types::ToSql;
use uuid::Uuid;

use crate::reconnect::Sent;

use super::{GameStore, WriteOutcome};

/// A write is sent at most this many times. Each further send follows a
/// reply that was lost and a read that showed the write did not land.
const MAX_SENDS: usize = 3;

const GAME_WRITE_ID_SQL: &str = "SELECT last_write_id::text FROM games WHERE game_id = $1";
const MATCH_WRITE_ID_SQL: &str = "SELECT last_write_id::text FROM matches WHERE match_id = $1";
const GAME_EXISTS_SQL: &str = "SELECT 1 FROM games WHERE game_id = $1";

/// Names one write. The statement stores it in the `last_write_id` column of
/// the row it changes, so that after a lost reply a read can tell whether
/// the write landed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WriteId(String);

impl WriteId {
    pub(super) fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// How the statement reports the rows it wrote.
#[derive(Debug, Clone, Copy)]
pub(super) enum Reply {
    RowsAffected,
    /// The statement returns one row whose first column counts the rows.
    CountColumn,
}

/// The read that shows whether a write whose reply was lost has landed.
pub(super) enum Landed<'a> {
    /// The game row carries the write id.
    GameWrite {
        game_id: &'a str,
        write_id: &'a WriteId,
    },
    /// The match row carries the write id.
    MatchWrite {
        match_id: &'a str,
        write_id: &'a WriteId,
    },
    /// The game row is gone.
    GameDeleted { game_id: &'a str },
}

/// What to do after one send of a write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Finish(WriteOutcome),
    /// Read whether the write landed. If it did not, `otherwise` decides.
    Confirm {
        otherwise: Unlanded,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unlanded {
    Resend,
    Finish(WriteOutcome),
}

/// Decides the next step from the reply to one send. A conditional write
/// that changed no rows is a conflict, unless an earlier send of the same
/// write lost its reply: then the rows it did not change may be the rows
/// that earlier send changed.
pub(super) fn step_after(sent: Sent<u64>, earlier_reply_lost: bool) -> Step {
    match sent {
        Sent::Replied(0) if earlier_reply_lost => Step::Confirm {
            otherwise: Unlanded::Finish(WriteOutcome::Conflict),
        },
        Sent::Replied(0) => Step::Finish(WriteOutcome::Conflict),
        Sent::Replied(_) => Step::Finish(WriteOutcome::Written),
        Sent::ReplyLost => Step::Confirm {
            otherwise: Unlanded::Resend,
        },
    }
}

/// Every send of a write lost its reply, and the write never landed.
#[derive(Debug, Error)]
#[error("the reply to a write was lost {MAX_SENDS} times")]
pub struct RepliesLost;

impl GameStore {
    /// Sends a conditional write that is safe to send again only because it
    /// carries a write id or deletes a row by version. A lost reply never
    /// becomes a conflict when the write landed.
    pub(super) async fn send_write(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
        reply: Reply,
        landed: Landed<'_>,
    ) -> Result<WriteOutcome, anyhow::Error> {
        let mut earlier_reply_lost = false;
        for _ in 0..MAX_SENDS {
            let sent = self.send_once(sql, params, reply).await?;
            match step_after(sent, earlier_reply_lost) {
                Step::Finish(outcome) => return Ok(outcome),
                Step::Confirm { otherwise } => {
                    if self.has_landed(&landed).await? {
                        return Ok(WriteOutcome::Written);
                    }
                    match otherwise {
                        Unlanded::Finish(outcome) => return Ok(outcome),
                        Unlanded::Resend => {
                            tracing::warn!("a write lost its reply and did not land, resending");
                        }
                    }
                }
            }
            earlier_reply_lost |= sent == Sent::ReplyLost;
        }
        Err(RepliesLost.into())
    }

    async fn send_once(
        &self,
        sql: &str,
        params: &[&(dyn ToSql + Sync)],
        reply: Reply,
    ) -> Result<Sent<u64>, anyhow::Error> {
        match reply {
            Reply::RowsAffected => self.db.execute_once(sql, params).await,
            Reply::CountColumn => Ok(self
                .db
                .query_one_once(sql, params)
                .await?
                .map(|row| row.get::<_, i64>(0).unsigned_abs())),
        }
    }

    async fn has_landed(&self, landed: &Landed<'_>) -> Result<bool, anyhow::Error> {
        let (sql, key, write_id) = match landed {
            Landed::GameWrite { game_id, write_id } => {
                (GAME_WRITE_ID_SQL, *game_id, Some(*write_id))
            }
            Landed::MatchWrite { match_id, write_id } => {
                (MATCH_WRITE_ID_SQL, *match_id, Some(*write_id))
            }
            Landed::GameDeleted { game_id } => (GAME_EXISTS_SQL, *game_id, None),
        };
        let row = self.db.query_opt(sql, &[&key]).await?;
        Ok(match write_id {
            Some(write_id) => row
                .and_then(|row| row.get::<_, Option<String>>(0))
                .is_some_and(|stored| stored == write_id.as_str()),
            None => row.is_none(),
        })
    }
}
