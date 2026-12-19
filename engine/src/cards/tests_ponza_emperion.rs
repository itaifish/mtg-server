use super::tests_ponza_support::{is_on_battlefield, is_tapped};
use super::tests_rakdos_support::settle;
use super::tests_support::{
    add_mana, attack_bob, cast, custom_permanent, game, go_to_end_step, in_hand, in_library, life,
    object, permanent, player, resolve, ALICE, BOB,
};
use crate::engine::actions::legality::{LIFE_CANNOT_CHANGE, NOT_ENOUGH_LIFE};
use crate::engine::actions::tests_support::{assert_illegal, creature};
use crate::engine::actions::{activate_ability, pass_priority, play_land};
use crate::game::card::CardDefinition;
use crate::game::keyword::Keyword;
use crate::game::mana::ManaType;

const EMPERION: &str = "Platinum Emperion";
const STARTING_LIFE: i32 = 20;
const BOLT_DAMAGE: i32 = 3;
const FETCH: usize = 0;
const LIFELINK_POWER: i32 = 4;

fn lifelinker() -> CardDefinition {
    let mut definition = creature(LIFELINK_POWER, LIFELINK_POWER);
    definition.keywords.insert(Keyword::Lifelink, 1);
    definition
}

#[test]
fn damage_does_not_change_the_life_total_of_the_controller_of_platinum_emperion() {
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(ALICE)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn the_opponent_of_platinum_emperion_still_loses_life() {
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);

    cast(&mut state, ALICE, bolt, vec![player(BOB)]).unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - BOLT_DAMAGE);
}

// CR 119.7
#[test]
fn the_controller_of_platinum_emperion_gains_no_life_from_lifelink() {
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let attacker = custom_permanent(&mut state, ALICE, lifelinker());

    attack_bob(&mut state, &[attacker]);
    go_to_end_step(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - LIFELINK_POWER);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
    assert_eq!(state.life_gained_this_turn(ALICE), 0);
}

// CR 119.8
#[test]
fn the_controller_of_platinum_emperion_cannot_pay_life_for_a_fetch_land() {
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let mesa = permanent(&mut state, ALICE, "Arid Mesa");
    in_library(&mut state, ALICE, &["Mountain"]);

    assert_illegal(
        activate_ability(&mut state, ALICE, mesa, FETCH, vec![], &[]),
        LIFE_CANNOT_CHANGE,
    );
    assert!(is_on_battlefield(&state, mesa));
}

// CR 119.8, 614.12
#[test]
fn a_shock_land_enters_tapped_and_asks_nothing_beside_platinum_emperion() {
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let foundry = in_hand(&mut state, ALICE, "Sacred Foundry");

    play_land(&mut state, ALICE, foundry).unwrap();

    assert!(state.pending_decision.is_none());
    assert!(is_tapped(&state, foundry));
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn the_life_total_changes_again_once_platinum_emperion_is_gone() {
    let mut state = game();
    let emperion = permanent(&mut state, ALICE, EMPERION);
    let path = in_hand(&mut state, BOB, "Path to Exile");
    let bolt = in_hand(&mut state, ALICE, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Red, 1);
    add_mana(&mut state, BOB, ManaType::White, 1);

    cast(&mut state, ALICE, bolt, vec![player(ALICE)]).unwrap();
    pass_priority(&mut state, ALICE).unwrap();
    cast(&mut state, BOB, path, vec![object(emperion)]).unwrap();
    settle(&mut state);

    assert!(!is_on_battlefield(&state, emperion));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - BOLT_DAMAGE);
}

#[test]
fn platinum_emperion_is_an_eight_eight_artifact_creature_golem() {
    let mut state = game();
    let emperion = permanent(&mut state, ALICE, EMPERION);

    let card = state.effective_card(emperion).unwrap();
    assert_eq!((card.power, card.toughness), (Some(8), Some(8)));
    assert_eq!(card.subtypes, ["Golem"]);
    assert!(state.life_total_cant_change(ALICE));
    assert!(!state.life_total_cant_change(BOB));
}

// CR 119.8
#[test]
fn the_controller_of_platinum_emperion_is_told_their_life_cannot_change_when_paying_phyrexian_mana()
{
    let mut state = game();
    permanent(&mut state, ALICE, EMPERION);
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let growth = in_hand(&mut state, ALICE, "Mutagenic Growth");

    assert_illegal(
        cast(&mut state, ALICE, growth, vec![object(bears)]),
        LIFE_CANNOT_CHANGE,
    );
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn a_player_short_of_life_is_told_there_is_not_enough_life() {
    let mut state = game();
    state.get_player_mut(ALICE).unwrap().life_total = 1;
    let bears = permanent(&mut state, ALICE, "Grizzly Bears");
    let growth = in_hand(&mut state, ALICE, "Mutagenic Growth");

    assert_illegal(
        cast(&mut state, ALICE, growth, vec![object(bears)]),
        NOT_ENOUGH_LIFE,
    );
}
