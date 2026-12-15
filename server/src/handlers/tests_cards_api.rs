use mtg_server_sdk::error::GetCardError;
use mtg_server_sdk::input::{GetCardInput, ListImplementedCardsInput};
use mtg_server_sdk::server::request::extension::Extension;

use super::cards::{get_card, list_implemented_cards};

fn card_name(name: &str) -> mtg_server_sdk::input::get_card_input::Name {
    name.to_string().try_into().unwrap()
}

fn page_limit(limit: i32) -> mtg_server_sdk::input::list_implemented_cards_input::Limit {
    limit.try_into().unwrap()
}

fn page_offset(offset: i32) -> mtg_server_sdk::input::list_implemented_cards_input::Offset {
    offset.try_into().unwrap()
}

#[tokio::test]
async fn list_implemented_cards_pages_the_sorted_registry() {
    let first = list_implemented_cards(ListImplementedCardsInput {
        limit: Some(page_limit(10)),
        offset: Some(page_offset(0)),
    })
    .await
    .unwrap();

    assert_eq!(first.cards.len(), 10);
    assert_eq!(first.next_offset, Some(10));
    assert!(first.total_count >= 10);
    assert!(first
        .cards
        .iter()
        .any(|entry| entry.name == "Ajani's Pridemate"));

    let second = list_implemented_cards(ListImplementedCardsInput {
        limit: Some(page_limit(10)),
        offset: first.next_offset.map(page_offset),
    })
    .await
    .unwrap();

    assert_ne!(first.cards[0].name, second.cards[0].name);
    assert!(second.cards.iter().all(|entry| !entry.summary.is_empty()));
}

#[tokio::test]
#[ignore = "needs Postgres at MTG_TEST_DATABASE_URL"]
async fn get_card_reads_the_seeded_cards_table_by_front_face_name() {
    use serde_json::json;
    use tokio_postgres::NoTls;

    let url = std::env::var("MTG_TEST_DATABASE_URL").expect("MTG_TEST_DATABASE_URL must be set");
    let (client, connection) = tokio_postgres::connect(&url, NoTls).await.unwrap();
    tokio::spawn(connection);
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

    let bolt_id = "test-bolt".to_string();
    let bolt_name = "Lightning Bolt".to_string();
    let bolt_oracle = "bolt-oracle".to_string();
    let bolt_type = "Instant".to_string();
    let bolt_cost = "{R}".to_string();
    let bolt_text = "Lightning Bolt deals 3 damage to any target.".to_string();
    let bolt_colors = json!(["R"]);
    let bolt_json = json!({});
    client
        .execute(
            "INSERT INTO cards (id, oracle_id, name, type_line, mana_cost, oracle_text, colors, scryfall_json) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8) ON CONFLICT (id) DO UPDATE SET \
             oracle_id = EXCLUDED.oracle_id, name = EXCLUDED.name, type_line = EXCLUDED.type_line, \
             mana_cost = EXCLUDED.mana_cost, oracle_text = EXCLUDED.oracle_text, \
             colors = EXCLUDED.colors, scryfall_json = EXCLUDED.scryfall_json",
            &[
                &bolt_id,
                &bolt_oracle,
                &bolt_name,
                &bolt_type,
                &bolt_cost,
                &bolt_text,
                &bolt_colors,
                &bolt_json,
            ],
        )
        .await
        .unwrap();

    let ajani_id = "test-ajani".to_string();
    let ajani_name = "Ajani, Nacatl Pariah // Ajani, Nacatl Avenger".to_string();
    let ajani_json = json!({
        "card_faces": [
            {
                "name": "Ajani, Nacatl Pariah",
                "mana_cost": "{1}{W}",
                "type_line": "Legendary Creature — Cat Warrior",
                "oracle_text": "When Ajani enters, create a 1/1 white Cat Warrior creature token.",
                "colors": ["W"],
                "power": "1",
                "toughness": "2"
            },
            {
                "name": "Ajani, Nacatl Avenger",
                "mana_cost": "",
                "type_line": "Legendary Planeswalker — Ajani",
                "oracle_text": "+1: Put a +1/+1 counter on target creature.",
                "colors": ["R", "W"],
                "loyalty": "3"
            }
        ]
    });
    client
        .execute(
            "INSERT INTO cards (id, oracle_id, name, scryfall_json) VALUES ($1,$2,$3,$4) \
             ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, scryfall_json = EXCLUDED.scryfall_json",
            &[&ajani_id, &bolt_oracle, &ajani_name, &ajani_json],
        )
        .await
        .unwrap();

    let db = crate::reconnect::Db::connect_url(&url).await.unwrap();
    let store = crate::store::GameStore::new(db).await.unwrap();

    let bolt = get_card(
        GetCardInput {
            name: card_name("Lightning Bolt"),
        },
        Extension(store.clone()),
    )
    .await
    .unwrap();
    assert_eq!(bolt.card.type_line, "Instant");
    assert_eq!(bolt.card.mana_cost, "{R}");
    assert!(bolt.card.oracle_text.contains("deals 3 damage"));
    assert_eq!(
        bolt.card.image_url,
        "https://api.scryfall.com/cards/named?exact=Lightning%20Bolt&format=image&version=normal"
    );

    let ajani = get_card(
        GetCardInput {
            name: card_name("Ajani, Nacatl Pariah"),
        },
        Extension(store.clone()),
    )
    .await
    .unwrap();
    assert_eq!(ajani.card.faces.len(), 2);
    assert_eq!(ajani.card.faces[1].name, "Ajani, Nacatl Avenger");

    let missing = get_card(
        GetCardInput {
            name: card_name("Not A Real Card"),
        },
        Extension(store),
    )
    .await;
    assert!(matches!(missing, Err(GetCardError::NotFoundError(_))));

    for id in [&bolt_id, &ajani_id] {
        client
            .execute("DELETE FROM cards WHERE id = $1", &[id])
            .await
            .unwrap();
    }
}
