use super::bot::{Bot, BotAction};
use super::mana::{mana_sources, survivable_sources};
use super::modal_sources::protect_modal_targets;
use super::style::Style;
use crate::cards::tokens;
use crate::engine::actions::tests_support::{
    in_hand, in_library, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::legal_actions::for_player;
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::state::GameState;

const SEEDS: u64 = 20;
const TEST_OF_COURAGE: &str = "Test of Courage";
const FOREST: &str = "Forest";
const SMALL_ARTIFACT: &str = "Amulet of Vigor";
const FOLLOW_UP_STEPS: usize = 10;
const STYLES: [Style; 3] = [Style::Classic, Style::Extended, Style::Purposeful];

struct Table {
    state: GameState,
    spell: ObjectId,
    treasure: ObjectId,
}

fn table(forests: usize) -> Table {
    let mut state = main_phase_game();
    for _ in 0..forests {
        on_battlefield(&mut state, ALICE, registered(FOREST));
    }
    let treasure = on_battlefield(&mut state, ALICE, CardDefinition::from(tokens::treasure()));
    let spell = in_hand(&mut state, ALICE, registered(TEST_OF_COURAGE));
    Table {
        state,
        spell,
        treasure,
    }
}

fn kept_sources(table: &Table) -> Vec<ObjectId> {
    let listed = mana_sources(&for_player(&table.state, ALICE));
    let sources = survivable_sources(&table.state, ALICE, listed);
    protect_modal_targets(&table.state, ALICE, table.spell, sources)
        .iter()
        .map(|source| source.object_id)
        .collect()
}

fn put_a_card_in_the_graveyard(state: &mut GameState, owner: &str) {
    in_library(state, owner, 1);
    let zones = state
        .player_zones
        .get_mut(owner)
        .expect("the player has zones");
    let card = zones.library.pop().expect("the card is in the library");
    zones.graveyard.push(card);
}

#[test]
fn the_only_target_of_the_only_usable_mode_is_not_spent_on_mana() {
    let table = table(1);

    let kept = kept_sources(&table);

    assert!(!kept.contains(&table.treasure));
    assert_eq!(kept.len(), 1);
}

#[test]
fn a_target_an_opponent_controls_frees_the_treasure() {
    let mut table = table(1);
    on_battlefield(&mut table.state, BOB, registered(SMALL_ARTIFACT));

    assert!(kept_sources(&table).contains(&table.treasure));
}

#[test]
fn another_mode_with_a_target_frees_the_treasure() {
    let mut table = table(1);
    put_a_card_in_the_graveyard(&mut table.state, BOB);

    assert!(kept_sources(&table).contains(&table.treasure));
}

#[test]
fn a_spell_without_modes_keeps_every_source() {
    let mut table = table(1);
    let forest = in_hand(&mut table.state, ALICE, registered(FOREST));
    table.spell = forest;

    assert_eq!(kept_sources(&table).len(), 2);
}

#[test]
fn the_bot_does_not_sacrifice_the_only_target_to_cast_the_spell() {
    for style in STYLES {
        for seed in 0..SEEDS {
            let mut table = table(0);
            let mut bot = Bot::new(seed, style);

            let action = bot.step(&mut table.state);

            let action =
                action.unwrap_or_else(|failure| panic!("{style:?} seed {seed}: {failure:?}"));
            assert!(
                !matches!(action, Some(BotAction::Cast { taps, .. }) if taps > 0),
                "{style:?} seed {seed}: {action:?}"
            );
            assert!(table.state.battlefield.contains(&table.treasure));
            for _ in 0..FOLLOW_UP_STEPS {
                if let Err(failure) = bot.step(&mut table.state) {
                    panic!("{style:?} seed {seed}: {failure:?}");
                }
            }
            assert!(
                bot.anomalies.is_empty(),
                "{style:?} seed {seed}: {:?}",
                bot.anomalies
            );
        }
    }
}

#[test]
fn the_bot_pays_with_the_forest_and_keeps_the_treasure() {
    for style in STYLES {
        for seed in 0..SEEDS {
            let mut table = table(1);

            let mut bot = Bot::new(seed, style);

            let action = bot.step(&mut table.state);

            let action =
                action.unwrap_or_else(|failure| panic!("{style:?} seed {seed}: {failure:?}"));
            assert!(
                bot.anomalies.is_empty(),
                "{style:?} seed {seed}: {:?}",
                bot.anomalies
            );
            assert!(
                matches!(action, Some(BotAction::Cast { ref card, .. }) if card == TEST_OF_COURAGE),
                "{style:?} seed {seed}: {action:?}"
            );
            assert!(table.state.battlefield.contains(&table.treasure));
        }
    }
}
