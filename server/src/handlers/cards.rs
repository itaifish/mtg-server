use std::sync::Arc;

use mtg_engine::cards::card_by_oracle_id;
use mtg_server_sdk::error::{
    GetCardError, GetCardImageError, ListImplementedCardsError, NotFoundError, ServerError,
};
use mtg_server_sdk::server::request::extension::Extension;
use mtg_server_sdk::{input, output};

use crate::conversions::{card_data, implemented_cards_page};
use crate::store::GameStore;

const SCRYFALL_NAMED_CARD_URL: &str = "https://api.scryfall.com/cards/named";
const DEFAULT_IMAGE_VERSION: &str = "normal";
const CARD_NOT_FOUND_MESSAGE: &str = "is not a card in the card data table";
const CARD_LOOKUP_FAILED_MESSAGE: &str = "card data is unavailable";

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

/// Public card data by exact name. It reads the seeded card table, so it needs
/// no player token and reveals no hidden information.
pub async fn get_card(
    input: input::GetCardInput,
    Extension(store): Extension<Arc<GameStore>>,
) -> Result<output::GetCardOutput, GetCardError> {
    let record = store
        .card_record(input.name.as_str())
        .await
        .map_err(|error| {
            tracing::error!(%error, "card lookup failed");
            GetCardError::ServerError(ServerError {
                message: CARD_LOOKUP_FAILED_MESSAGE.into(),
            })
        })?
        .ok_or_else(|| {
            GetCardError::NotFoundError(NotFoundError {
                message: format!("{} {CARD_NOT_FOUND_MESSAGE}", input.name.as_str()),
            })
        })?;
    let image_url = scryfall_image_url(input.name.as_str(), DEFAULT_IMAGE_VERSION);
    Ok(output::GetCardOutput {
        card: card_data(&record, image_url),
    })
}

pub async fn list_implemented_cards(
    input: input::ListImplementedCardsInput,
) -> Result<output::ListImplementedCardsOutput, ListImplementedCardsError> {
    Ok(implemented_cards_page(
        input.limit.map(|limit| limit.into_inner()),
        input.offset.map(|offset| offset.into_inner()),
    ))
}
