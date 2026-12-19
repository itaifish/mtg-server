use mtg_engine::cards::card_by_name;
use mtg_server_sdk::input::GetCardImageInput;

use super::cards::{get_card_image, scryfall_image_url};

#[test]
fn url_encodes_the_card_name_and_the_version() {
    let url = scryfall_image_url("Guide of Souls", "art_crop");

    assert_eq!(
        url,
        "https://api.scryfall.com/cards/named?exact=Guide%20of%20Souls&format=image&version=art_crop"
    );
}

#[test]
fn version_cannot_add_a_query_parameter() {
    let url = scryfall_image_url("Forest", "normal&exact=Island");

    assert!(url.ends_with("&version=normal%26exact%3DIsland"), "{url}");
}

#[tokio::test]
async fn known_oracle_id_is_looked_up_by_card_name() {
    let oracle_id = card_by_name("Lightning Bolt").unwrap().oracle_id.clone();

    let output = get_card_image(GetCardImageInput {
        oracle_id,
        version: None,
    })
    .await
    .unwrap();

    assert_eq!(
        output.image_url,
        scryfall_image_url("Lightning Bolt", "normal")
    );
}

#[tokio::test]
async fn unknown_oracle_id_is_tried_as_a_card_name() {
    let output = get_card_image(GetCardImageInput {
        oracle_id: "Black Lotus".into(),
        version: Some("small".into()),
    })
    .await
    .unwrap();

    assert_eq!(output.image_url, scryfall_image_url("Black Lotus", "small"));
}
