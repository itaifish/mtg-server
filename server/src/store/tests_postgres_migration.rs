//! A schema migration that fails must stop the server rather than leave every
//! later save failing.

use std::env;

use uuid::Uuid;

use super::tests_postgres::connect;
use super::GameStore;
use crate::reconnect::Db;

const DATABASE_URL_ENV_VAR: &str = "MTG_TEST_DATABASE_URL";
/// Postgres refuses a column past this number, and a dropped column keeps its number.
const MAX_COLUMNS: i16 = 1600;

/// A separate schema, so the test can break `games` without touching the table other tests use.
struct ScratchSchema {
    name: String,
}

impl ScratchSchema {
    async fn new() -> Self {
        let name = format!("mtg_migration_{}", Uuid::new_v4().simple());
        connect()
            .await
            .execute(&format!("CREATE SCHEMA {name}"), &[])
            .await
            .expect("create the scratch schema");
        Self { name }
    }

    async fn db(&self) -> Db {
        let url = env::var(DATABASE_URL_ENV_VAR)
            .unwrap_or_else(|_| panic!("{DATABASE_URL_ENV_VAR} must be set"));
        Db::connect_url(&format!("{url} options='-c search_path={}'", self.name))
            .await
            .expect("connect to the scratch schema")
    }

    async fn drop(self) {
        connect()
            .await
            .execute(&format!("DROP SCHEMA {} CASCADE", self.name), &[])
            .await
            .expect("drop the scratch schema");
    }
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn a_column_the_store_cannot_add_stops_the_store() {
    let schema = ScratchSchema::new().await;
    GameStore::new(schema.db().await)
        .await
        .expect("create the schema");

    let db = schema.db().await;
    db.execute("ALTER TABLE games DROP COLUMN name", &[])
        .await
        .expect("drop name");
    let rows = db
        .query(
            "SELECT max(attnum) FROM pg_attribute WHERE attrelid = 'games'::regclass",
            &[],
        )
        .await
        .expect("count the columns");
    let last: i16 = rows[0].get(0);
    let fillers: Vec<String> = (last + 1..=MAX_COLUMNS)
        .map(|n| format!("ADD COLUMN filler_{n} BOOLEAN"))
        .collect();
    db.execute(&format!("ALTER TABLE games {}", fillers.join(", ")), &[])
        .await
        .expect("fill the table to the column limit");

    let error = GameStore::new(schema.db().await)
        .await
        .err()
        .expect("the store refuses a table it cannot add name to");
    schema.drop().await;
    let message = format!("{error:?}");
    assert!(message.contains("at most 1600 columns"), "{message}");
}
