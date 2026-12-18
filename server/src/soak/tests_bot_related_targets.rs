use super::bot::Bot;
use super::spectacle::spectacle_cast;
use super::style::Style;
use crate::engine::actions::legality::check_targets_from;
use crate::engine::actions::tests_support::{
    creature, in_hand, main_phase_game, on_battlefield, registered, ALICE, BOB,
};
use crate::engine::legal_actions::for_player;
use crate::game::casting::CastWay;
use crate::game::effect::target_requirements;
use crate::game::mana::{Color, ManaCost, ManaSymbol};
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const BLAZE: &str = "Searing Blaze";
const SKEWER: &str = "Skewer the Critics";
const SEEDS: u64 = 40;
const SIZE: i32 = 2;
const LIFE_LOST: u32 = 1;

fn three_players_with_creatures() -> GameState {
    let mut state = main_phase_game();
    state.add_player(Player::new(CAROL, CAROL_NAME));
    for owner in [ALICE, BOB, CAROL] {
        on_battlefield(&mut state, owner, creature(SIZE, SIZE));
    }
    state
}

// CR 115.1: Searing Blaze's creature is one that the first target's
// player controls.
#[test]
fn a_bot_aims_a_related_target_at_a_permanent_of_the_player_it_chose() {
    let mut state = three_players_with_creatures();
    let blaze = in_hand(&mut state, ALICE, registered(BLAZE));
    let effect = registered(BLAZE).spell_effect.unwrap();
    let requirements = target_requirements(&effect);

    for seed in 0..SEEDS {
        let targets = Bot::new(seed, Style::Classic)
            .choose_targets(&state, ALICE, blaze, (&requirements, None))
            .unwrap();

        let checked = check_targets_from(&state, ALICE, Some(blaze), &requirements, &targets);
        assert!(checked.is_ok(), "seed {seed}: {targets:?}");
    }
}

// CR 702.137a
#[test]
fn a_bot_casts_for_the_spectacle_cost_when_the_engine_lists_it() {
    let mut state = main_phase_game();
    let skewer = in_hand(&mut state, ALICE, registered(SKEWER));

    assert_eq!(
        spectacle_cast(&state, &for_player(&state, ALICE), skewer),
        None
    );

    state.lose_life(BOB, LIFE_LOST);

    let red = ManaCost {
        symbols: vec![ManaSymbol::Colored(Color::Red)],
    };
    assert_eq!(
        spectacle_cast(&state, &for_player(&state, ALICE), skewer),
        Some((CastWay::Alternative(0), red))
    );
}
