use std::iter;

use mtg_engine::game::state::GameStatus;
use mtg_server_sdk::model as api;

use super::{deck_entries, sideboard_entries};
use crate::conversions::Convert;
use crate::store::GameListItem;

const LAND_COUNT: i32 = 17;
const CREATURE_COUNT: i32 = 13;
const MAX_DECK_CARDS: i32 = 1000;
const MAX_DECK_ENTRIES: usize = 250;

fn entry(card_name: &str, count: i32) -> (&str, i32) {
    (card_name, count)
}

#[test]
fn decklist_converts_names_and_counts() {
    let entries = deck_entries([
        entry("Forest", LAND_COUNT),
        entry("Grizzly Bears", CREATURE_COUNT),
    ])
    .unwrap();

    let converted: Vec<(&str, u32)> = entries
        .iter()
        .map(|e| (e.card_name.as_str(), e.count))
        .collect();
    assert_eq!(converted, [("Forest", 17), ("Grizzly Bears", 13)]);
}

#[test]
fn negative_count_is_rejected_and_does_not_wrap() {
    let result = deck_entries([entry("Forest", LAND_COUNT), entry("Grizzly Bears", -1)]);

    let message = result.err().expect("negative count is an error");
    assert!(message.contains("Grizzly Bears"), "{message}");
}

#[test]
fn deck_at_the_size_limit_is_accepted() {
    let entries = deck_entries([entry("Forest", MAX_DECK_CARDS)]).unwrap();

    assert_eq!(entries[0].count, 1000);
}

#[test]
fn deck_over_the_size_limit_is_rejected() {
    assert!(deck_entries([entry("Forest", MAX_DECK_CARDS + 1)]).is_err());
    assert!(deck_entries([entry("Forest", MAX_DECK_CARDS), entry("Mountain", 1)]).is_err());
    assert!(deck_entries([entry("Forest", i32::MAX), entry("Mountain", i32::MAX)]).is_err());
}

#[test]
fn zero_count_is_rejected() {
    let message = deck_entries([entry("Forest", 0)])
        .err()
        .expect("zero count is an error");

    assert!(message.contains("Forest"), "{message}");
}

#[test]
fn too_many_entries_are_rejected_before_any_is_read() {
    let names: Vec<String> = (0..=MAX_DECK_ENTRIES)
        .map(|i| format!("Card {i}"))
        .collect();

    let message = deck_entries(names.iter().map(|name| (name.as_str(), 1)))
        .err()
        .expect("too many entries is an error");

    assert!(message.contains("entries"), "{message}");
}

#[test]
fn sideboard_with_more_entries_than_cards_allowed_is_rejected() {
    let names: Vec<String> = (0..16).map(|i| format!("Card {i}")).collect();

    assert!(sideboard_entries(names.iter().map(|name| (name.as_str(), 1))).is_err());
}

#[test]
fn empty_decklist_is_accepted() {
    assert!(deck_entries(iter::empty()).unwrap().is_empty());
}

#[test]
fn game_status_round_trips_through_the_api_type() {
    for status in [
        GameStatus::WaitingForPlayers,
        GameStatus::ChoosingPlayOrder,
        GameStatus::ResolvingMulligans,
        GameStatus::InProgress,
        GameStatus::Finished,
    ] {
        assert_eq!(
            GameStatus::convert(api::GameStatus::convert(status)),
            status
        );
    }
}

#[test]
fn list_item_keeps_its_status_in_the_summary() {
    let summary = api::GameSummary::from(GameListItem {
        game_id: "game".into(),
        name: "Friday Night".into(),
        status: GameStatus::ResolvingMulligans,
        player_count: 2,
        format: mtg_engine::deck::format::Format::Modern,
    });

    assert_eq!(summary.status, api::GameStatus::Mulligan);
    assert_eq!(summary.name, "Friday Night");
    assert_eq!(summary.player_count, 2);
    assert_eq!(summary.format, api::GameFormat::Modern);
}

#[test]
fn sideboard_accepts_fifteen_cards_and_rejects_sixteen() {
    let fifteen = sideboard_entries([entry("Forest", 15)]).unwrap();
    assert_eq!(fifteen[0].count, 15);
    assert!(sideboard_entries([entry("Forest", 16)]).is_err());
    assert!(sideboard_entries([entry("Forest", 10), entry("Mountain", 6),]).is_err());
}

#[test]
fn time_bank_presets_convert_to_the_engine_clock() {
    use mtg_engine::game::state::TimeBank;

    let presets = [
        (api::TimeBank::TenMinutes, 600_000),
        (api::TimeBank::TwentyFiveMinutes, 1_500_000),
        (api::TimeBank::FiftyMinutes, 3_000_000),
    ];

    for (preset, millis) in presets {
        assert_eq!(TimeBank::convert(&preset).millis(), millis, "{preset:?}");
    }
}
