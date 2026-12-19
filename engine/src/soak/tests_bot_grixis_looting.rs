use super::bot::Bot;
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, in_library, main_phase_game, on_battlefield};
use crate::game::card::CardDefinition;

const ALICE: &str = "alice";
const LOOTING: &str = "Faithless Looting";
const ARCHON: &str = "Archon of Cruelty";
const RED_SOURCES: [&str; 4] = [
    "Blood Crypt",
    "Steam Vents",
    "Raucous Theater",
    "Thundering Falls",
];
const SEEDS: u64 = 6;
const STEP_LIMIT: usize = 12;
const LIBRARY_CARDS: usize = 4;
const HAND_BEFORE: usize = 3;
const DISCARDED: usize = 2;
const STYLES: [Style; 3] = [Style::Classic, Style::Extended, Style::Purposeful];

fn card(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone()
}

#[test]
fn the_bot_casts_faithless_looting_and_discards_two_cards() {
    for style in STYLES {
        for seed in 1..=SEEDS {
            let mut state = main_phase_game();
            let land = RED_SOURCES[usize::try_from(seed).unwrap() % RED_SOURCES.len()];
            let looting = in_hand(&mut state, ALICE, card(LOOTING));
            in_hand(&mut state, ALICE, card(ARCHON));
            in_hand(&mut state, ALICE, card(ARCHON));
            in_library(&mut state, ALICE, LIBRARY_CARDS);
            on_battlefield(&mut state, ALICE, card(land));
            let mut bot = Bot::new(seed, style);

            for _ in 0..STEP_LIMIT {
                let resolved = state.player_zones[ALICE].graveyard.contains(&looting);
                if resolved && state.pending_decision.is_none() {
                    break;
                }
                let action = bot
                    .step(&mut state)
                    .unwrap_or_else(|failure| panic!("{style:?} seed {seed}: {failure:?}"));
                assert!(action.is_some(), "{style:?} seed {seed}: nobody could act");
            }

            let zones = &state.player_zones[ALICE];
            assert!(zones.graveyard.contains(&looting), "{style:?} seed {seed}");
            assert_eq!(
                zones.graveyard.len(),
                DISCARDED + 1,
                "{style:?} seed {seed}"
            );
            assert_eq!(zones.hand.len(), HAND_BEFORE - 1, "{style:?} seed {seed}");
        }
    }
}
