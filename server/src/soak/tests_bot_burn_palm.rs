use super::bot::Bot;
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{in_hand, main_phase_game, on_battlefield};
use crate::game::card::CardDefinition;

const ALICE: &str = "alice";
const BOB: &str = "bob";
const PALM: &str = "Deflecting Palm";
const SEEDS: u64 = 6;
const STEP_LIMIT: usize = 12;
const STYLES: [Style; 2] = [Style::Extended, Style::Purposeful];

fn card(name: &str) -> CardDefinition {
    card_by_name(name)
        .unwrap_or_else(|| panic!("unknown card: {name}"))
        .clone()
}

// CR 609.7a: the bot names a source as the Palm resolves. The Plains gives
// the white mana, since the bot taps a Mountain Plains land for red only.
#[test]
fn the_bot_casts_deflecting_palm_and_names_a_source() {
    for style in STYLES {
        for seed in 1..=SEEDS {
            let mut state = main_phase_game();
            let palm = in_hand(&mut state, ALICE, card(PALM));
            on_battlefield(&mut state, ALICE, card("Plains"));
            on_battlefield(&mut state, ALICE, card("Mountain"));
            on_battlefield(&mut state, BOB, card("Grizzly Bears"));
            let mut bot = Bot::new(seed, style);

            for _ in 0..STEP_LIMIT {
                let resolved = state.player_zones[ALICE].graveyard.contains(&palm);
                if resolved && state.pending_decision.is_none() {
                    break;
                }
                let action = bot
                    .step(&mut state)
                    .unwrap_or_else(|failure| panic!("{style:?} seed {seed}: {failure:?}"));
                assert!(action.is_some(), "{style:?} seed {seed}: nobody could act");
            }

            let deflections = &state.turn_trackers.deflections;
            assert_eq!(deflections.len(), 1, "{style:?} seed {seed}");
            assert_eq!(deflections[0].player, ALICE, "{style:?} seed {seed}");
            assert_eq!(deflections[0].deflector, palm, "{style:?} seed {seed}");
            assert!(
                state.battlefield.contains(&deflections[0].source),
                "{style:?} seed {seed}"
            );
        }
    }
}
