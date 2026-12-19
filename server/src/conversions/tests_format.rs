use mtg_engine::deck::format::Format;
use mtg_server_sdk::model as api;

use crate::conversions::Convert;

#[test]
fn every_api_format_round_trips() {
    for name in api::GameFormat::values() {
        let api_format = api::GameFormat::try_from(*name).unwrap();

        let format = Format::convert(api_format.clone());

        assert_eq!(api::GameFormat::convert(format), api_format);
    }
}

#[test]
fn display_names_match_the_api_names() {
    for name in api::GameFormat::values() {
        let format = Format::convert(api::GameFormat::try_from(*name).unwrap());

        assert_eq!(format.display_name().to_uppercase(), *name);
    }
}
