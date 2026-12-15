use mtg_server_sdk::error::GetCardImageError;
use mtg_server_sdk::{input, output};

use crate::cards::card_by_oracle_id;

const SCRYFALL_NAMED_CARD_URL: &str = "https://api.scryfall.com/cards/named";
const DEFAULT_IMAGE_VERSION: &str = "normal";

/// Scryfall finds an image by the exact card name.
pub(super) fn scryfall_image_url(card_name: &str, version: &str) -> String {
    format!(
        "{SCRYFALL_NAMED_CARD_URL}?exact={}&format=image&version={}",
        urlencoding::encode(card_name),
        urlencoding::encode(version),
    )
}

pub async fn get_card_image(
    input: input::GetCardImageInput,
) -> Result<output::GetCardImageOutput, GetCardImageError> {
    let version = input.version.as_deref().unwrap_or(DEFAULT_IMAGE_VERSION);
    // An oracle id that is not in the registry is tried as a card name.
    let card_name = card_by_oracle_id(&input.oracle_id)
        .map_or(input.oracle_id.as_str(), |card| card.name.as_str());

    Ok(output::GetCardImageOutput {
        image_url: scryfall_image_url(card_name, version),
    })
}
