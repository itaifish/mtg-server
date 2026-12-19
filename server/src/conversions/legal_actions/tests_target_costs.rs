//! CR 601.2f: the costs of a cast action that only some legal targets give,
//! as the API lists them.

use mtg_engine::engine::actions::tests_support::{main_phase_game, ALICE, BOB};
use mtg_engine::engine::actions::{cast_spell_with, pass_priority};
use mtg_engine::game::card::ObjectId;
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::{ManaType, SymbolPayment};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::tests_targeted_cost::{alice_casts, card, cast_action, strings, DISPUTE};

const BLUE_SPELL: &str = "Preordain";
const WHITE_SPELL: &str = "Silence";
const NO_MANA_SYMBOL: &str = "{0}";

struct Dispute {
    state: GameState,
    dispute: ObjectId,
    blue: ObjectId,
    white: ObjectId,
}

/// Bob holds Mystical Dispute and has priority. Alice's blue spell and
/// white spell are on the stack.
fn dispute_with_two_targets() -> Dispute {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    let blue = alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    let white = alice_casts(&mut state, WHITE_SPELL, ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();
    Dispute {
        state,
        dispute,
        blue,
        white,
    }
}

fn object_target(object_id: ObjectId) -> api::SpellTarget {
    api::SpellTarget::Object(api::ObjectTarget {
        object_id: object_id as i64,
    })
}

/// One payment for each symbol of the cost, with blue mana for every
/// symbol that needs mana.
fn blue_payment(symbols: &[String]) -> Vec<SymbolPayment> {
    symbols
        .iter()
        .map(|symbol| SymbolPayment {
            paid_with: if symbol == NO_MANA_SYMBOL {
                vec![]
            } else {
                vec![ManaType::Blue]
            },
        })
        .collect()
}

/// Bob casts the spell at the target with one blue mana in his pool and
/// the payment that the listed target cost asks for.
fn bob_pays_the_target_cost(game: &mut Dispute, target: ObjectId) -> bool {
    let action = cast_action(&game.state, game.dispute);
    let cost = &action.target_costs.unwrap()[0];
    game.state
        .get_player_mut(BOB)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, 1);
    let request = CastRequest {
        object_id: game.dispute,
        payment: Some(blue_payment(&cost.mana_cost)),
        targets: Some(vec![SpellTarget::Object(target)]),
        ..Default::default()
    };
    cast_spell_with(&mut game.state, BOB, request).is_ok()
}

#[test]
fn a_cost_that_some_targets_lower_is_listed_with_those_targets() {
    let game = dispute_with_two_targets();

    let action = cast_action(&game.state, game.dispute);

    assert_eq!(action.mana_cost, strings(&["{2}", "{U}"]));
    assert_eq!(
        action.target_costs,
        Some(vec![api::TargetCost {
            targets: vec![object_target(game.blue)],
            mana_cost: vec!["{U}".to_string()],
        }])
    );
}

#[test]
fn a_cost_that_every_target_lowers_has_no_target_costs() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    pass_priority(&mut state, ALICE).unwrap();

    let action = cast_action(&state, dispute);

    assert_eq!(action.target_costs, None);
}

#[test]
fn a_spell_with_one_cost_has_no_target_costs() {
    let mut state = main_phase_game();
    let bolt = card(&mut state, BOB, "Lightning Bolt");
    state.priority_index = 1;

    let action = cast_action(&state, bolt);

    assert_eq!(action.target_costs, None);
}

#[test]
fn the_listed_target_cost_pays_for_the_spell_at_one_of_its_targets() {
    let mut game = dispute_with_two_targets();
    let blue = game.blue;

    assert!(bob_pays_the_target_cost(&mut game, blue));
}

#[test]
fn the_listed_target_cost_does_not_pay_for_the_spell_at_another_target() {
    let mut game = dispute_with_two_targets();
    let white = game.white;

    assert!(!bob_pays_the_target_cost(&mut game, white));
}
