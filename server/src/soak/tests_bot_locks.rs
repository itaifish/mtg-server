use super::bot::Bot;
use super::bot_locks::attack_locks;
use super::style::Style;
use crate::cards::card_by_name;
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, ALICE, BOB,
};
use crate::game::card::{CardDefinition, ObjectId};
use crate::game::effect::TargetKind;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const SEEDS: u64 = 20;
const BRIDGE: &str = "Ensnaring Bridge";
const OTHER_ARTIFACT: &str = "Mind Stone";

fn card(name: &str) -> CardDefinition {
    card_by_name(name).unwrap().clone()
}

/// Bob controls Ensnaring Bridge and another artifact, and Alice controls
/// a creature with `power`.
fn bridge_game(power: i32, bob_hand: usize) -> (GameState, ObjectId, ObjectId) {
    let mut state = main_phase_game();
    let bridge = on_battlefield(&mut state, BOB, card(BRIDGE));
    let stone = on_battlefield(&mut state, BOB, card(OTHER_ARTIFACT));
    on_battlefield(&mut state, ALICE, creature(power, power));
    for _ in 0..bob_hand {
        in_hand(&mut state, BOB, CardDefinition::default());
    }
    (state, bridge, stone)
}

fn objects(ids: &[ObjectId]) -> Vec<SpellTarget> {
    ids.iter().copied().map(SpellTarget::Object).collect()
}

fn locks(state: &GameState, candidates: &[SpellTarget]) -> Vec<SpellTarget> {
    let refs: Vec<&SpellTarget> = candidates.iter().collect();
    attack_locks(state, ALICE, &refs)
        .into_iter()
        .cloned()
        .collect()
}

// CR 508.1c
#[test]
fn a_bridge_that_stops_a_creature_from_attacking_is_a_lock() {
    let (state, bridge, stone) = bridge_game(2, 1);

    assert_eq!(
        locks(&state, &objects(&[stone, bridge])),
        objects(&[bridge])
    );
}

#[test]
fn a_bridge_is_no_lock_while_every_creature_can_attack() {
    let (state, bridge, stone) = bridge_game(2, 2);

    assert_eq!(locks(&state, &objects(&[stone, bridge])), vec![]);
}

#[test]
fn a_bridge_is_no_lock_for_a_player_with_no_creatures() {
    let (state, bridge, _) = bridge_game(2, 0);
    let target = SpellTarget::Object(bridge);

    assert!(attack_locks(&state, BOB, &[&target]).is_empty());
}

#[test]
fn a_bot_that_plays_to_win_aims_at_the_bridge_and_a_classic_bot_does_not_always() {
    let (state, bridge, _) = bridge_game(2, 0);
    let source = state.battlefield.iter().copied().last().unwrap();
    let requirements = vec![vec![TargetKind::Artifact]];
    let aimed_at_bridge = |style: Style| {
        (0..SEEDS)
            .filter(|seed| {
                let chosen = Bot::new(*seed, style)
                    .choose_targets(&state, ALICE, source, (&requirements, None))
                    .unwrap();
                chosen == objects(&[bridge])
            })
            .count() as u64
    };

    assert_eq!(aimed_at_bridge(Style::Purposeful), SEEDS);
    assert!(aimed_at_bridge(Style::Classic) < SEEDS);
}
