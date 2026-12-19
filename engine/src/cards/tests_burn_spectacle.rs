//! CR 702.137a: Skewer the Critics' spectacle cost is a way to cast it.

use super::tests_burn_support::{cast_with_red, SPELL_DAMAGE, STARTING_LIFE};
use super::tests_support::{add_mana, game, in_hand, life, player, resolve, ALICE, BOB};
use crate::engine::actions::{cast_spell_with, resolve_choice, ActionError};
use crate::engine::legal_actions::{for_player, AlternativeWayCost, LegalAction};
use crate::game::card::ObjectId;
use crate::game::casting::{AlternativeCostKind, CastRequest, CastWay};
use crate::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use crate::game::state::{DecisionAnswer, DecisionKind, GameState};

const SKEWER: &str = "Skewer the Critics";
const LIFE_LOST: u32 = 1;
const ONE_RED: u32 = 1;
const THREE_RED: u32 = 3;
const SPECTACLE: CastWay = CastWay::Alternative(0);
const MANA_COST_OPTION: u32 = 0;
const WAYS: [&str; 2] = ["Mana cost {2}{R}", "Spectacle {R}"];

fn red() -> ManaSymbol {
    ManaSymbol::Colored(Color::Red)
}

fn red_in_pool(state: &GameState) -> u32 {
    let pool = &state.get_player(ALICE).unwrap().mana_pool;
    pool.available(ManaType::Red)
}

fn cast_way(
    state: &mut GameState,
    skewer: ObjectId,
    way: CastWay,
    red: u32,
) -> Result<(), ActionError> {
    add_mana(state, ALICE, ManaType::Red, red);
    let request = CastRequest {
        object_id: skewer,
        targets: Some(vec![player(BOB)]),
        way: Some(way),
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request)
}

/// The mana cost and the alternative costs of Alice's cast action.
fn listed_costs(state: &GameState, skewer: ObjectId) -> (ManaCost, Vec<AlternativeWayCost>) {
    for_player(state, ALICE)
        .into_iter()
        .find_map(|action| match action {
            LegalAction::CastSpell {
                object_id,
                mana_cost,
                alternative_costs,
                ..
            } if object_id == skewer => Some((mana_cost, alternative_costs)),
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_cast_action_lists_spectacle_once_an_opponent_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    let mana_cost = ManaCost {
        symbols: vec![ManaSymbol::Generic(2), red()],
    };

    assert_eq!(listed_costs(&state, skewer), (mana_cost.clone(), vec![]));

    state.lose_life(BOB, LIFE_LOST);

    let spectacle = AlternativeWayCost {
        kind: AlternativeCostKind::Spectacle,
        mana_cost: ManaCost {
            symbols: vec![red()],
        },
        description: None,
    };
    assert_eq!(listed_costs(&state, skewer), (mana_cost, vec![spectacle]));
}

#[test]
fn the_spectacle_way_is_refused_before_an_opponent_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.lose_life(ALICE, LIFE_LOST);

    let refused = cast_way(&mut state, skewer, SPECTACLE, THREE_RED);

    assert!(refused.is_err());
    assert!(state.stack.is_empty());
}

#[test]
fn the_spectacle_way_pays_one_red_and_records_the_alternative_cost() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.lose_life(BOB, LIFE_LOST);

    cast_way(&mut state, skewer, SPECTACLE, THREE_RED).unwrap();

    assert_eq!(red_in_pool(&state), THREE_RED - ONE_RED);
    let record = state.cast_record(skewer).unwrap();
    assert_eq!(record.way, SPECTACLE);
    assert_eq!(record.alternative, Some(AlternativeCostKind::Spectacle));

    resolve(&mut state);
    assert_eq!(
        life(&state, BOB),
        STARTING_LIFE - LIFE_LOST as i32 - SPELL_DAMAGE
    );
}

// CR 118.9: the caster may still pay the mana cost.
#[test]
fn the_mana_cost_stays_three_after_an_opponent_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.lose_life(BOB, LIFE_LOST);

    let short = cast_way(&mut state, skewer, CastWay::Normal, ONE_RED);
    assert!(short.is_err());
    cast_way(&mut state, skewer, CastWay::Normal, THREE_RED - ONE_RED).unwrap();

    assert_eq!(red_in_pool(&state), 0);
    assert_eq!(state.cast_record(skewer).unwrap().alternative, None);
}

// CR 601.2b: the caster chooses between the two costs.
#[test]
fn a_cast_that_names_no_way_asks_which_cost_to_pay() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);
    state.lose_life(BOB, LIFE_LOST);

    cast_with_red(&mut state, ALICE, skewer, THREE_RED, vec![player(BOB)]).unwrap();

    let decision = state.pending_decision.clone().unwrap();
    let DecisionKind::ChooseMode { options, .. } = decision.kind else {
        panic!("the cast asks for the way");
    };
    assert_eq!(options, WAYS);

    resolve_choice(
        &mut state,
        ALICE,
        DecisionAnswer::Modes(vec![MANA_COST_OPTION]),
    )
    .unwrap();
    assert_eq!(red_in_pool(&state), 0);
    assert_eq!(state.cast_record(skewer).unwrap().way, CastWay::Normal);
}

#[test]
fn a_cast_that_names_no_way_pays_the_mana_cost_before_an_opponent_lost_life() {
    let mut state = game();
    let skewer = in_hand(&mut state, ALICE, SKEWER);

    cast_with_red(&mut state, ALICE, skewer, THREE_RED, vec![player(BOB)]).unwrap();

    assert!(state.pending_decision.is_none());
    assert_eq!(red_in_pool(&state), 0);
}
