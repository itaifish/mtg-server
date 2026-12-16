use thiserror::Error;
use tokio_postgres::types::ToSql;
use uuid::Uuid;

use crate::reconnect::Sent;

use super::{GameStore, WriteOutcome};

/// A write is sent at most this many times. Each further send follows a
/// reply that was lost and a read that showed the write did not land.
const MAX_SENDS: usize = 3;

/// How far one write moves the version of the row it changes.
const VERSIONS_PER_WRITE: i64 = 1;

const GAME_WRITE_ID_SQL: &str = "SELECT last_write_id::text, version FROM games WHERE game_id = $1";
const MATCH_WRITE_ID_SQL: &str =
    "SELECT last_write_id::text, version FROM matches WHERE match_id = $1";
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

/// The row a write expects to find.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Base {
    /// The write inserts the row.
    Absent,
    /// The write changes the row saved at this version.
    Version(i64),
}

/// The read that shows whether a write whose reply was lost has landed.
pub(super) enum Landed<'a> {
    /// The game row carries the write id.
    GameWrite {
        game_id: &'a str,
        write_id: &'a WriteId,
        base: Base,
    },
    /// The match row carries the write id.
    MatchWrite {
        match_id: &'a str,
        write_id: &'a WriteId,
        base: Base,
    },
    /// The game row is gone.
    GameDeleted { game_id: &'a str },
}

/// What the read after a lost reply showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ReadBack {
    Landed,
    NotLanded,
    /// Another write changed the row before the read-back, and the row cannot
    /// show whether this write landed first.
    Unknown,
}

/// The row a write id read-back found: its write id and version.
pub(super) type WrittenRow = (Option<String>, i64);

/// Judges a write id read-back. Every write adds one to the version. A row
/// at most one version past the base with another write id was changed by
/// one other write at most, so this write did not land. Further on, this
/// write may be one of the changes, and that case is `Unknown`.
pub(super) fn judge_write(row: Option<WrittenRow>, write_id: &WriteId, base: Base) -> ReadBack {
    let Some((stored_id, version)) = row else {
        return ReadBack::NotLanded;
    };
    if stored_id.as_deref() == Some(write_id.as_str()) {
        return ReadBack::Landed;
    }
    match base {
        Base::Version(expected) if version <= expected + VERSIONS_PER_WRITE => ReadBack::NotLanded,
        Base::Absent | Base::Version(_) => ReadBack::Unknown,
    }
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

/// A write lost its reply and another write changed the row before the
/// read-back, so nobody knows whether this write landed. Sending it again
/// or rerunning the change could apply it twice.
#[derive(Debug, Error)]
#[error("a write lost its reply and the row changed before the read-back")]
pub struct Unconfirmed;

impl GameStore {
    /// Sends a conditional write that is safe to send again only because it
    /// carries a write id or deletes a row by version. A lost reply never
    /// becomes a conflict when the write landed. When another write changed
    /// the row before the read-back, this returns `Unconfirmed` and sends
    /// nothing more.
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
                Step::Confirm { otherwise } => match self.read_back(&landed).await? {
                    ReadBack::Landed => return Ok(WriteOutcome::Written),
                    ReadBack::Unknown => {
                        tracing::warn!("a write lost its reply and the row changed since");
                        return Err(Unconfirmed.into());
                    }
                    ReadBack::NotLanded => match otherwise {
                        Unlanded::Finish(outcome) => return Ok(outcome),
                        Unlanded::Resend => {
                            tracing::warn!("a write lost its reply and did not land, resending");
                        }
                    },
                },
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

    async fn read_back(&self, landed: &Landed<'_>) -> Result<ReadBack, anyhow::Error> {
        let (sql, key, write_id, base) = match landed {
            Landed::GameWrite {
                game_id,
                write_id,
                base,
            } => (GAME_WRITE_ID_SQL, *game_id, *write_id, *base),
            Landed::MatchWrite {
                match_id,
                write_id,
                base,
            } => (MATCH_WRITE_ID_SQL, *match_id, *write_id, *base),
            Landed::GameDeleted { game_id } => {
                let row = self.db.query_opt(GAME_EXISTS_SQL, &[game_id]).await?;
                return Ok(if row.is_none() {
                    ReadBack::Landed
                } else {
                    ReadBack::NotLanded
                });
            }
        };
        let row = self.db.query_opt(sql, &[&key]).await?;
        let written = row.map(|row| (row.get::<_, Option<String>>(0), row.get::<_, i64>(1)));
        Ok(judge_write(written, write_id, base))
    }
}
