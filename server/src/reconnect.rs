use std::future::Future;
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::sync::{Mutex, RwLock};
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Row};

use crate::db::ConnectionConfig;

struct Connection {
    generation: u64,
    client: Arc<Client>,
}

/// What became of a statement that is sent once and never retried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent<T> {
    Replied(T),
    /// The connection died before the reply arrived, so the statement may or
    /// may not have committed. The client is already rebuilt.
    ReplyLost,
}

impl<T> Sent<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Sent<U> {
        match self {
            Self::Replied(value) => Sent::Replied(f(value)),
            Self::ReplyLost => Sent::ReplyLost,
        }
    }
}

/// A Postgres client that opens a fresh connection when its connection dies.
/// Reads run concurrently on the current client. A connection error rebuilds
/// the client once. `execute`, `query` and their variants then retry the
/// statement once, so they are only for statements that are safe to run
/// twice. A write that is not runs through `execute_once` or
/// `query_one_once`.
#[derive(Clone)]
pub struct Db {
    config: ConnectionConfig,
    connection: Arc<RwLock<Connection>>,
    reconnect_lock: Arc<Mutex<()>>,
    #[cfg(test)]
    replies_to_lose: Arc<AtomicUsize>,
    #[cfg(test)]
    sends_to_drop: Arc<AtomicUsize>,
}

impl Db {
    pub async fn connect() -> Result<Self, anyhow::Error> {
        Self::with_config(ConnectionConfig::from_env()?).await
    }

    #[cfg(test)]
    pub(crate) async fn connect_url(url: &str) -> Result<Self, anyhow::Error> {
        Self::with_config(ConnectionConfig::from_parts(url.to_string(), false)).await
    }

    async fn with_config(config: ConnectionConfig) -> Result<Self, anyhow::Error> {
        let client = Arc::new(config.connect().await?);
        Ok(Self {
            config,
            connection: Arc::new(RwLock::new(Connection {
                generation: 0,
                client,
            })),
            reconnect_lock: Arc::new(Mutex::new(())),
            #[cfg(test)]
            replies_to_lose: Arc::new(AtomicUsize::new(0)),
            #[cfg(test)]
            sends_to_drop: Arc::new(AtomicUsize::new(0)),
        })
    }

    async fn snapshot(&self) -> (u64, Arc<Client>) {
        let connection = self.connection.read().await;
        (connection.generation, connection.client.clone())
    }

    async fn reconnect(&self, failed_generation: u64) -> Result<(), anyhow::Error> {
        let _guard = self.reconnect_lock.lock().await;
        {
            let connection = self.connection.read().await;
            if connection.generation != failed_generation {
                return Ok(());
            }
        }

        let client = Arc::new(self.config.connect().await?);
        let mut connection = self.connection.write().await;
        connection.generation = connection.generation.wrapping_add(1);
        connection.client = client;
        Ok(())
    }

    async fn run<T, F, Fut>(&self, operation: F) -> Result<T, anyhow::Error>
    where
        F: Fn(Arc<Client>) -> Fut,
        Fut: Future<Output = Result<T, tokio_postgres::Error>>,
    {
        let (generation, client) = self.snapshot().await;
        match operation(client).await {
            Ok(value) => Ok(value),
            Err(error) if is_connection_error(&error) => {
                tracing::warn!(%error, "postgres connection lost, reconnecting");
                self.reconnect(generation).await?;
                let (_, client) = self.snapshot().await;
                Ok(operation(client).await?)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Sends the statement once. A connection error rebuilds the client and
    /// reports `ReplyLost` instead of sending the statement again.
    async fn run_once<T, F, Fut>(&self, operation: F) -> Result<Sent<T>, anyhow::Error>
    where
        F: FnOnce(Arc<Client>) -> Fut,
        Fut: Future<Output = Result<T, tokio_postgres::Error>>,
    {
        let (generation, client) = self.snapshot().await;
        #[cfg(test)]
        if take_one(&self.sends_to_drop) {
            self.reconnect(generation).await?;
            return Ok(Sent::ReplyLost);
        }
        match operation(client).await {
            Ok(value) => {
                #[cfg(test)]
                if take_one(&self.replies_to_lose) {
                    self.reconnect(generation).await?;
                    return Ok(Sent::ReplyLost);
                }
                Ok(Sent::Replied(value))
            }
            Err(error) if is_connection_error(&error) => {
                tracing::warn!(%error, "postgres connection lost during a write, reconnecting");
                self.reconnect(generation).await?;
                Ok(Sent::ReplyLost)
            }
            Err(error) => Err(error.into()),
        }
    }

    pub async fn execute_once(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Sent<u64>, anyhow::Error> {
        self.run_once(|client| async move { client.execute(query, params).await })
            .await
    }

    pub async fn query_one_once(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Sent<Row>, anyhow::Error> {
        self.run_once(|client| async move { client.query_one(query, params).await })
            .await
    }

    pub async fn execute(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<u64, anyhow::Error> {
        self.run(|client| async move { client.execute(query, params).await })
            .await
    }

    pub async fn query(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Vec<Row>, anyhow::Error> {
        self.run(|client| async move { client.query(query, params).await })
            .await
    }

    pub async fn query_one(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Row, anyhow::Error> {
        self.run(|client| async move { client.query_one(query, params).await })
            .await
    }

    pub async fn query_opt(
        &self,
        query: &str,
        params: &[&(dyn ToSql + Sync)],
    ) -> Result<Option<Row>, anyhow::Error> {
        self.run(|client| async move { client.query_opt(query, params).await })
            .await
    }

    pub async fn health_check(&self) -> Result<(), anyhow::Error> {
        self.query_one("SELECT 1", &[]).await.map(|_| ())
    }

    #[cfg(test)]
    pub(crate) async fn backend_pid(&self) -> Result<i32, anyhow::Error> {
        let row = self.query_one("SELECT pg_backend_pid()", &[]).await?;
        Ok(row.get(0))
    }

    #[cfg(test)]
    pub(crate) async fn connection_is_closed(&self) -> bool {
        self.connection.read().await.client.is_closed()
    }

    /// Makes the next `count` statements sent through `execute_once` or
    /// `query_one_once` commit and then lose their reply: the client drops
    /// its connection after the statement returns, like a network failure
    /// between the commit and the reply.
    #[cfg(test)]
    pub(crate) fn lose_replies(&self, count: usize) {
        self.replies_to_lose.store(count, Ordering::SeqCst);
    }

    /// Makes the next `count` statements sent through `execute_once` or
    /// `query_one_once` fail before they reach Postgres: the client drops its
    /// connection and the statement never runs.
    #[cfg(test)]
    pub(crate) fn drop_sends(&self, count: usize) {
        self.sends_to_drop.store(count, Ordering::SeqCst);
    }
}

#[cfg(test)]
fn take_one(counter: &AtomicUsize) -> bool {
    counter
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
            left.checked_sub(1)
        })
        .is_ok()
}

/// Connect using DB_SECRET (Secrets Manager JSON) or DATABASE_URL (local dev).
pub async fn connect() -> Result<Db, anyhow::Error> {
    Db::connect().await
}

fn is_connection_error(error: &tokio_postgres::Error) -> bool {
    if error.is_closed() {
        return true;
    }

    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        if cause.downcast_ref::<std::io::Error>().is_some() {
            return true;
        }
        source = cause.source();
    }
    false
}
