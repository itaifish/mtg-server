use super::tests_affinity_support::cast_way;
use super::tests_allosaurus_support::{choose_objects, offered};
use super::tests_amulet_lands::choose_named;
use super::tests_ponza_support::{alice_has_priority, bobs_turn, is_tapped};
use super::tests_support::{
    add_mana, cast, game, graveyard, hand, in_graveyard, in_hand, in_library, life, object,
    permanent, player, resolve, ALICE, BOB,
};
use super::tests_valakut_support::{FOREST, MOUNTAIN, STARTING_LIFE};
use crate::engine::actions::{activate_ability, cast_spell_with};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const COLLAPSE: &str = "Mine Collapse";
const FARSEEK: &str = "Farseek";
const WRENN: &str = "Wrenn and Six";
const INVIGORATOR: &str = "Hexhaven Invigorator";
const STOMPING_GROUND: &str = "Stomping Ground";
const SACRIFICE_A_MOUNTAIN: CastWay = CastWay::Alternative(0);
const COLLAPSE_DAMAGE: u32 = 5;
const COLLAPSE_MANA: u32 = 4;
const FARSEEK_MANA: u32 = 2;
const WRENN_LOYALTY: u32 = 3;
const WRENN_PLUS: usize = 0;
const WRENN_MINUS: usize = 1;

fn cast_wrenn(state: &mut GameState) -> ObjectId {
    let wrenn = in_hand(state, ALICE, WRENN);
    add_mana(state, ALICE, ManaType::Red, 1);
    add_mana(state, ALICE, ManaType::Green, 1);
    cast(state, ALICE, wrenn, vec![]).unwrap();
    resolve(state);
    wrenn
}

fn loyalty(state: &GameState, wrenn: ObjectId) -> u32 {
    state.objects[&wrenn].total_loyalty()
}

// CR 118.9: on Alice's turn she may sacrifice a Mountain in place of the
// mana cost.
#[test]
fn mine_collapse_sacrifices_a_mountain_on_your_turn_for_five_damage() {
    let mut state = game();
    let collapse = in_hand(&mut state, ALICE, COLLAPSE);
    let mountain = permanent(&mut state, ALICE, MOUNTAIN);
    permanent(&mut state, ALICE, FOREST);
    let invigorator = permanent(&mut state, BOB, INVIGORATOR);

    cast_way(
        &mut state,
        ALICE,
        collapse,
        SACRIFICE_A_MOUNTAIN,
        vec![object(invigorator)],
    );
    if state.pending_decision.is_some() {
        assert_eq!(offered(&state), vec![mountain]);
        choose_objects(&mut state, ALICE, &[mountain]);
    }
    resolve(&mut state);

    assert!(graveyard(&state, ALICE).contains(&mountain));
    assert_eq!(state.objects[&invigorator].damage_marked, COLLAPSE_DAMAGE);
}

#[test]
fn mine_collapse_cannot_sacrifice_a_mountain_on_an_opponents_turn() {
    let mut state = game();
    let collapse = in_hand(&mut state, ALICE, COLLAPSE);
    permanent(&mut state, ALICE, MOUNTAIN);
    let invigorator = permanent(&mut state, BOB, INVIGORATOR);
    bobs_turn(&mut state);
    alice_has_priority(&mut state);

    let refused = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: collapse,
            targets: Some(vec![object(invigorator)]),
            way: Some(SACRIFICE_A_MOUNTAIN),
            ..Default::default()
        },
    );
    assert!(refused.is_err());

    add_mana(&mut state, ALICE, ManaType::Red, COLLAPSE_MANA);
    cast(&mut state, ALICE, collapse, vec![object(invigorator)]).unwrap();
}

// CR 701.23: Farseek finds a card with one of the four land types, tapped.
#[test]
fn farseek_finds_a_mountain_card_tapped_and_not_a_forest() {
    let mut state = game();
    let farseek = in_hand(&mut state, ALICE, FARSEEK);
    let ground = in_library(&mut state, ALICE, &[FOREST, STOMPING_GROUND])[1];
    add_mana(&mut state, ALICE, ManaType::Green, FARSEEK_MANA);

    cast(&mut state, ALICE, farseek, vec![]).unwrap();
    resolve(&mut state);
    choose_named(&mut state, ALICE, STOMPING_GROUND);

    assert!(state.battlefield.contains(&ground));
    assert!(is_tapped(&state, ground));
    assert!(!hand(&state, ALICE).contains(&ground));
}

#[test]
fn wrenn_and_six_plus_one_returns_a_land_card_from_the_graveyard_to_hand() {
    let mut state = game();
    let wrenn = cast_wrenn(&mut state);
    let mountain = in_graveyard(&mut state, ALICE, MOUNTAIN);

    activate_ability(
        &mut state,
        ALICE,
        wrenn,
        WRENN_PLUS,
        vec![object(mountain)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert!(hand(&state, ALICE).contains(&mountain));
    assert_eq!(loyalty(&state, wrenn), WRENN_LOYALTY + 1);
}

// CR 115.1b: "up to one target" can be activated with no target.
#[test]
fn wrenn_and_six_plus_one_can_be_activated_with_no_target() {
    let mut state = game();
    let wrenn = cast_wrenn(&mut state);

    activate_ability(&mut state, ALICE, wrenn, WRENN_PLUS, vec![], &[]).unwrap();
    resolve(&mut state);

    assert_eq!(loyalty(&state, wrenn), WRENN_LOYALTY + 1);
}

#[test]
fn wrenn_and_six_minus_one_deals_one_damage_to_any_target() {
    let mut state = game();
    let wrenn = cast_wrenn(&mut state);

    activate_ability(
        &mut state,
        ALICE,
        wrenn,
        WRENN_MINUS,
        vec![player(BOB)],
        &[],
    )
    .unwrap();
    resolve(&mut state);

    assert_eq!(life(&state, BOB), STARTING_LIFE - 1);
    assert_eq!(loyalty(&state, wrenn), WRENN_LOYALTY - 1);
}
