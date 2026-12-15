use std::future::Future;
use std::sync::Arc;

use tokio::sync::{Mutex, RwLock};
use tokio_postgres::types::ToSql;
use tokio_postgres::{Client, Row};

use crate::db::ConnectionConfig;

struct Connection {
    generation: u64,
    client: Arc<Client>,
}

/// A Postgres client that opens a fresh connection when its connection dies.
/// Reads run concurrently on the current client. A connection error rebuilds
/// the client once, then the caller's statement is retried once on it.
#[derive(Clone)]
pub struct Db {
    config: ConnectionConfig,
    connection: Arc<RwLock<Connection>>,
    reconnect_lock: Arc<Mutex<()>>,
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
