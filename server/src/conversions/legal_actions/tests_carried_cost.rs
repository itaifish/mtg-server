//! The lower cost of a cast action comes from the action. The conversion
//! does not work it out from the game.

use mtg_engine::cards::card_by_name;
use mtg_engine::engine::actions::tests_support::{in_hand, main_phase_game, ALICE, BOB};
use mtg_engine::engine::actions::{cast_spell_with, pass_priority};
use mtg_engine::engine::legal_actions::{LegalAction, TargetedCost};
use mtg_engine::game::card::{CardType, ObjectId};
use mtg_engine::game::casting::CastRequest;
use mtg_engine::game::mana::{Color, ManaCost, ManaSymbol, ManaType};
use mtg_engine::game::stack::SpellTarget;
use mtg_engine::game::state::GameState;
use mtg_server_sdk::model as api;

use super::legal_action_info;
use super::tests_targeted_cost::{alice_casts, card, cast_action, DISPUTE};

const BLUE_SPELL: &str = "Preordain";
const WHITE_SPELL: &str = "Silence";

fn cost(symbols: &[ManaSymbol]) -> ManaCost {
    ManaCost {
        symbols: symbols.to_vec(),
    }
}

fn object_target(object_id: ObjectId) -> api::SpellTarget {
    api::SpellTarget::Object(api::ObjectTarget {
        object_id: object_id as i64,
    })
}

// The game has no spell on the stack and nobody can cast the card, so a
// cost worked out from the game would be absent.
#[test]
fn the_target_costs_are_those_of_the_action() {
    let mut state = main_phase_game();
    let bolt = card(&mut state, BOB, "Lightning Bolt");
    let blue = ManaSymbol::Colored(Color::Blue);
    let action = LegalAction::CastSpell {
        object_id: bolt,
        target_requirements: vec![],
        fewest_targets: None,
        mana_cost: cost(&[ManaSymbol::Generic(2), blue]),
        targeted_cost: Some(TargetedCost {
            mana_cost: cost(&[ManaSymbol::Generic(0), blue]),
            targets: vec![SpellTarget::Player(ALICE.to_string())],
        }),
        bestow_target: None,
        alternative_costs: vec![],
    };

    let info = legal_action_info(action, &state);

    assert_eq!(
        info.target_costs,
        Some(vec![api::TargetCost {
            targets: vec![api::SpellTarget::Player(api::PlayerTarget {
                player_id: ALICE.to_string(),
            })],
            mana_cost: vec!["{U}".to_string()],
        }])
    );
    assert_eq!(
        info.description.as_deref(),
        Some("Costs {U} with one of these targets: alice.")
    );
}

/// Alice casts a copy of the blue sorcery that is an instant, so it joins
/// the first copy on the stack.
fn alice_casts_the_blue_spell_as_an_instant(state: &mut GameState) -> ObjectId {
    let mut definition = card_by_name(BLUE_SPELL).unwrap().clone();
    definition.card_types = vec![CardType::Instant];
    let spell = in_hand(state, ALICE, definition);
    state
        .get_player_mut(ALICE)
        .unwrap()
        .mana_pool
        .add(ManaType::Blue, 1);
    let request = CastRequest {
        object_id: spell,
        ..Default::default()
    };
    cast_spell_with(state, ALICE, request).unwrap();
    spell
}

#[test]
fn two_spells_with_one_name_are_listed_by_object_id() {
    let mut state = main_phase_game();
    let dispute = card(&mut state, BOB, DISPUTE);
    let first = alice_casts(&mut state, BLUE_SPELL, ManaType::Blue);
    let second = alice_casts_the_blue_spell_as_an_instant(&mut state);
    alice_casts(&mut state, WHITE_SPELL, ManaType::White);
    pass_priority(&mut state, ALICE).unwrap();

    let action = cast_action(&state, dispute);

    let targets = action.target_costs.unwrap().remove(0).targets;
    assert_eq!(targets.len(), 2);
    assert!(targets.contains(&object_target(first)));
    assert!(targets.contains(&object_target(second)));
}
