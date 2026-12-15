use std::env;
use std::future::Future;

use tokio_postgres::Client;

const DB_SECRET_ENV_VAR: &str = "DB_SECRET";
const DATABASE_URL_ENV_VAR: &str = "DATABASE_URL";
const DEFAULT_DB_PORT: u16 = 5432;
const DEFAULT_DB_USER: &str = "mtg_admin";
const DEFAULT_DB_NAME: &str = "mtg";
const DEFAULT_DB_HOST: &str = "localhost";

#[derive(Clone)]
pub(crate) struct ConnectionConfig {
    connection_string: String,
    tls: bool,
}

impl ConnectionConfig {
    pub(crate) fn from_env() -> Result<Self, anyhow::Error> {
        let secret = env::var(DB_SECRET_ENV_VAR)
            .or_else(|_| env::var(DATABASE_URL_ENV_VAR))
            .expect("DB_SECRET or DATABASE_URL must be set");

        if secret.starts_with('{') {
            let value: serde_json::Value = serde_json::from_str(&secret)?;
            let connection_string = format!(
                "host={} port={} user={} password={} dbname={}",
                value["host"].as_str().unwrap_or(DEFAULT_DB_HOST),
                value["port"]
                    .as_u64()
                    .and_then(|port| u16::try_from(port).ok())
                    .unwrap_or(DEFAULT_DB_PORT),
                value["username"].as_str().unwrap_or(DEFAULT_DB_USER),
                value["password"].as_str().unwrap_or(""),
                value["dbname"].as_str().unwrap_or(DEFAULT_DB_NAME),
            );
            Ok(Self::from_parts(connection_string, true))
        } else {
            Ok(Self::from_parts(secret, false))
        }
    }

    pub(crate) fn from_parts(connection_string: String, tls: bool) -> Self {
        Self {
            connection_string,
            tls,
        }
    }

    pub(crate) async fn connect(&self) -> Result<Client, anyhow::Error> {
        let client = if self.tls {
            let tls_connector = native_tls::TlsConnector::new()?;
            let tls = postgres_native_tls::MakeTlsConnector::new(tls_connector);
            let (client, connection) =
                tokio_postgres::connect(&self.connection_string, tls).await?;
            spawn_connection(connection);
            client
        } else {
            let (client, connection) =
                tokio_postgres::connect(&self.connection_string, tokio_postgres::NoTls).await?;
            spawn_connection(connection);
            client
        };
        Ok(client)
    }
}

pub(crate) fn spawn_connection(
    connection: impl Future<Output = Result<(), tokio_postgres::Error>> + Send + 'static,
) {
    tokio::spawn(async move {
        if let Err(error) = connection.await {
            tracing::error!(%error, "postgres connection error");
        }
    });
}
