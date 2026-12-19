use super::bot::{harms_the_caster, Bot};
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
use crate::game::stack::SpellTarget;
use crate::game::state::{GameState, Player};

const CAROL: &str = "carol";
const CAROL_NAME: &str = "Carol";
const BLAZE: &str = "Searing Blaze";
const SKEWER: &str = "Skewer the Critics";
const SEEDS: u64 = 40;
const PAIR_SEEDS: u64 = 1000;
const STYLES: [Style; 3] = [Style::Classic, Style::Extended, Style::Purposeful];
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

// CR 115.1: the player and "target creature that player controls" are a
// pair, so the bot picks the opponent whenever the opponent has a creature.
#[test]
fn a_bot_aims_a_related_pair_at_the_opponent_and_a_creature_of_theirs() {
    let mut state = main_phase_game();
    on_battlefield(&mut state, ALICE, creature(SIZE, SIZE));
    let theirs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let blaze = in_hand(&mut state, ALICE, registered(BLAZE));
    let effect = registered(BLAZE).spell_effect.unwrap();
    let requirements = target_requirements(&effect);
    let at_the_opponent = vec![
        SpellTarget::Player(BOB.to_string()),
        SpellTarget::Object(theirs),
    ];

    for style in STYLES {
        for seed in 0..PAIR_SEEDS {
            let targets = Bot::new(seed, style)
                .choose_targets(&state, ALICE, blaze, (&requirements, None))
                .unwrap();

            assert_eq!(targets, at_the_opponent, "{style:?} seed {seed}");
        }
    }
}

// CR 115.1: with no creature on the other side the one legal pair is the
// caster and a creature of the caster.
#[test]
fn a_related_pair_aimed_at_the_caster_harms_the_caster() {
    let mut state = main_phase_game();
    let mine = on_battlefield(&mut state, ALICE, creature(SIZE, SIZE));
    let blaze = in_hand(&mut state, ALICE, registered(BLAZE));
    let effect = registered(BLAZE).spell_effect.unwrap();
    let requirements = target_requirements(&effect);
    let at_the_caster = vec![
        SpellTarget::Player(ALICE.to_string()),
        SpellTarget::Object(mine),
    ];

    for seed in 0..SEEDS {
        let targets = Bot::new(seed, Style::Purposeful)
            .choose_targets(&state, ALICE, blaze, (&requirements, None))
            .unwrap();
        assert_eq!(targets, at_the_caster, "seed {seed}");
    }
    assert!(harms_the_caster(
        &state,
        ALICE,
        &requirements,
        &at_the_caster
    ));

    let theirs = on_battlefield(&mut state, BOB, creature(SIZE, SIZE));
    let at_the_opponent = [
        SpellTarget::Player(BOB.to_string()),
        SpellTarget::Object(theirs),
    ];
    assert!(!harms_the_caster(
        &state,
        ALICE,
        &requirements,
        &at_the_opponent
    ));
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
