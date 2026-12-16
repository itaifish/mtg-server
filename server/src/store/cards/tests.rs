use serde_json::{json, Value};
use tokio_postgres::{Client, NoTls};

use super::{CARD_BY_NAME_SQL, CARD_INDEX_STATEMENTS};
use crate::reconnect::Db;
use crate::store::GameStore;

const INDEX_NAMES: [&str; 3] = [
    "idx_cards_name",
    "idx_cards_front_face",
    "idx_cards_back_face",
];
const SPLIT_CARD_ID: &str = "test-lookup-wear-tear";
const SPLIT_CARD_NAME: &str = "Wear // Tear";
const FACE_NAMED_CARD_ID: &str = "test-lookup-wear";
const FACE_NAMED_CARD_NAME: &str = "Wear";

fn indexed_expression(statement: &str) -> &str {
    let start = statement.find("ON cards (").expect("index on cards") + "ON cards (".len();
    &statement[start..statement.len() - 1]
}

#[test]
fn every_index_expression_appears_in_the_lookup() {
    for statement in CARD_INDEX_STATEMENTS {
        let expression = indexed_expression(statement);
        assert!(
            CARD_BY_NAME_SQL.contains(&format!("WHERE {expression} = $1")),
            "lookup does not filter on {expression}"
        );
    }
}

#[test]
fn every_index_has_a_name_the_plan_check_expects() {
    for (statement, name) in CARD_INDEX_STATEMENTS.iter().zip(INDEX_NAMES) {
        assert!(statement.contains(name), "{statement} is not {name}");
    }
}

async fn test_client(url: &str) -> Client {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.unwrap();
    tokio::spawn(connection);
    client
}

async fn insert_card(client: &Client, id: &str, name: &str, scryfall_json: Value) {
    client
        .execute(
            "INSERT INTO cards (id, name, scryfall_json) VALUES ($1, $2, $3) \
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, \
             scryfall_json = EXCLUDED.scryfall_json",
            &[&id, &name, &scryfall_json],
        )
        .await
        .unwrap();
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn lookup_matches_full_and_face_names_through_the_indexes() {
    let url = std::env::var("MTG_TEST_DATABASE_URL").expect("MTG_TEST_DATABASE_URL must be set");
    let client = test_client(&url).await;
    client
        .batch_execute(
            "CREATE TABLE IF NOT EXISTS cards (
                id TEXT PRIMARY KEY,
                oracle_id TEXT,
                name TEXT NOT NULL,
                type_line TEXT,
                mana_cost TEXT,
                oracle_text TEXT,
                power TEXT,
                toughness TEXT,
                loyalty TEXT,
                colors JSONB,
                scryfall_json JSONB NOT NULL
            )",
        )
        .await
        .unwrap();
    insert_card(&client, SPLIT_CARD_ID, SPLIT_CARD_NAME, json!({})).await;

    let store = GameStore::new(Db::connect_url(&url).await.unwrap())
        .await
        .unwrap();
    store.migrate_card_lookup().await;

    for name in [SPLIT_CARD_NAME, "Wear", "Tear"] {
        let record = store.card_record(name).await.unwrap();
        assert_eq!(
            record.map(|record| record.name).as_deref(),
            Some(SPLIT_CARD_NAME),
            "{name}"
        );
    }
    assert!(store
        .card_record("Not A Real Card")
        .await
        .unwrap()
        .is_none());
    assert!(store.card_record("Wear //").await.unwrap().is_none());

    insert_card(&client, FACE_NAMED_CARD_ID, FACE_NAMED_CARD_NAME, json!({})).await;
    let exact = store.card_record(FACE_NAMED_CARD_NAME).await.unwrap();
    assert_eq!(
        exact.map(|record| record.name).as_deref(),
        Some(FACE_NAMED_CARD_NAME)
    );

    client
        .batch_execute("SET enable_seqscan = off")
        .await
        .unwrap();
    let plan: Vec<String> = client
        .query(&format!("EXPLAIN {CARD_BY_NAME_SQL}"), &[&"Wear"])
        .await
        .unwrap()
        .iter()
        .map(|row| row.get(0))
        .collect();
    let plan = plan.join("\n");
    for name in INDEX_NAMES {
        assert!(plan.contains(name), "plan does not use {name}:\n{plan}");
    }
    assert!(!plan.contains("Seq Scan"), "plan scans the table:\n{plan}");

    for id in [SPLIT_CARD_ID, FACE_NAMED_CARD_ID] {
        client
            .execute("DELETE FROM cards WHERE id = $1", &[&id])
            .await
            .unwrap();
    }
}
