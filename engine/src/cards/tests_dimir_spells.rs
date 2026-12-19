use super::tests_support::{
    add_mana, cast, game, graveyard, in_graveyard, in_hand, in_library, life, object, permanent,
    player, resolve, ALICE, BOB,
};
use crate::engine::actions::cast_spell_with;
use crate::game::casting::{AlternativeCostKind, CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::state::GameState;

const STARTING_LIFE: i32 = 20;

fn bob_casts(state: &mut GameState) {
    state.active_player_index = 1;
    state.priority_index = 1;
}

fn alice_has_priority(state: &mut GameState) {
    state.priority_index = 0;
}

#[test]
fn counterspell_counters_a_spell() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let counter = in_hand(&mut state, ALICE, "Counterspell");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 2);
    bob_casts(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, counter, vec![object(bolt)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bolt));
}

#[test]
fn spell_snare_counters_only_mana_value_two() {
    let mut state = game();
    let frog = in_hand(&mut state, BOB, "Psychic Frog");
    let snare = in_hand(&mut state, ALICE, "Spell Snare");
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Black, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    bob_casts(&mut state);
    cast(&mut state, BOB, frog, vec![]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, snare, vec![object(frog)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&frog));
}

#[test]
fn force_of_negation_exiles_the_countered_spell() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let force = in_hand(&mut state, ALICE, "Force of Negation");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 3);
    bob_casts(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, force, vec![object(bolt)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(!graveyard(&state, BOB).contains(&bolt));
}

#[test]
fn force_of_negation_can_be_cast_by_exiling_a_blue_card() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let force = in_hand(&mut state, ALICE, "Force of Negation");
    let blue_card = in_hand(&mut state, ALICE, "Counterspell");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    bob_casts(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: force,
            targets: Some(vec![object(bolt)]),
            way: Some(CastWay::Alternative(0)),
            cost_objects: Some(vec![blue_card]),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bolt));
    assert!(state.exile.contains(&blue_card));
    assert!(card_alternative_is_pitch(&state, force));
}

fn card_alternative_is_pitch(_state: &GameState, _force: u64) -> bool {
    let card = super::card_by_name("Force of Negation").unwrap();
    card.casting.alternative_costs[0].kind == AlternativeCostKind::Pitch
}

#[test]
fn drown_in_the_loch_counters_when_the_graveyard_is_large_enough() {
    let mut state = game();
    let bolt = in_hand(&mut state, BOB, "Lightning Bolt");
    let drown = in_hand(&mut state, ALICE, "Drown in the Loch");
    in_graveyard(&mut state, BOB, "Grizzly Bears");
    add_mana(&mut state, BOB, ManaType::Red, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    bob_casts(&mut state);
    cast(&mut state, BOB, bolt, vec![player(ALICE)]).unwrap();
    alice_has_priority(&mut state);

    cast(&mut state, ALICE, drown, vec![object(bolt)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bolt));
}

#[test]
fn drown_in_the_loch_destroys_a_creature_when_the_graveyard_is_large_enough() {
    let mut state = game();
    let harbinger = permanent(&mut state, BOB, "Grizzly Bears");
    let drown = in_hand(&mut state, ALICE, "Drown in the Loch");
    in_graveyard(&mut state, BOB, "Grizzly Bears");
    in_graveyard(&mut state, BOB, "Lightning Bolt");
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, drown, vec![object(harbinger)]).unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&harbinger));
}

#[test]
fn cling_to_dust_gains_life_for_a_creature_card() {
    let mut state = game();
    let bears = in_graveyard(&mut state, BOB, "Grizzly Bears");
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, cling, vec![object(bears)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&bears));
    assert_eq!(life(&state, ALICE), STARTING_LIFE + 3);
}

#[test]
fn cling_to_dust_draws_for_a_noncreature_card() {
    let mut state = game();
    let spell = in_graveyard(&mut state, BOB, "Counterspell");
    let island = in_library(&mut state, ALICE, &["Island"])[0];
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    cast(&mut state, ALICE, cling, vec![object(spell)]).unwrap();
    resolve(&mut state);

    assert!(state.exile.contains(&spell));
    assert!(super::tests_support::hand(&state, ALICE).contains(&island));
}

#[test]
fn toxic_deluge_pays_x_life_and_shrinks_every_creature() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let frog = permanent(&mut state, ALICE, "Psychic Frog");
    let deluge = in_hand(&mut state, ALICE, "Toxic Deluge");
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: deluge,
            targets: Some(vec![]),
            x: Some(2),
            ..Default::default()
        },
    )
    .unwrap();
    resolve(&mut state);

    assert!(graveyard(&state, BOB).contains(&bears));
    assert!(graveyard(&state, ALICE).contains(&frog));
    assert_eq!(life(&state, ALICE), STARTING_LIFE - 2);
}

#[test]
fn toxic_deluge_has_pay_x_life_as_its_additional_cost() {
    let card = super::card_by_name("Toxic Deluge").unwrap();
    assert!(card.casting.announces_x);
    assert!(card.casting.additional_costs[0]
        .components
        .contains(&crate::game::casting::CostComponent::PayLifeX));
    assert!(!card.casting.additional_costs[0].optional);
}

#[test]
fn cling_to_dust_has_escape() {
    let card = super::card_by_name("Cling to Dust").unwrap();
    assert!(card
        .casting
        .alternative_costs
        .iter()
        .any(|cost| cost.kind == AlternativeCostKind::Escape));
}

#[test]
fn the_draw_for_cling_is_one_card() {
    let mut state = game();
    let spell = in_graveyard(&mut state, BOB, "Counterspell");
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    in_library(&mut state, ALICE, &["Island"]);

    cast(&mut state, ALICE, cling, vec![object(spell)]).unwrap();
    resolve(&mut state);

    assert_eq!(super::tests_support::hand(&state, ALICE).len(), 1);
    assert_eq!(life(&state, ALICE), STARTING_LIFE);
}

#[test]
fn cling_to_dust_targets_only_cards_in_graveyards() {
    let mut state = game();
    let bears = permanent(&mut state, BOB, "Grizzly Bears");
    let cling = in_hand(&mut state, ALICE, "Cling to Dust");
    add_mana(&mut state, ALICE, ManaType::Black, 1);

    assert!(cast(&mut state, ALICE, cling, vec![object(bears)]).is_err());
    assert!(state.battlefield.contains(&bears));
}

#[test]
fn force_of_negation_cannot_be_pitched_on_your_turn() {
    let mut state = game();
    let force = in_hand(&mut state, ALICE, "Force of Negation");
    let blue_card = in_hand(&mut state, ALICE, "Counterspell");

    let result = cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: force,
            targets: Some(vec![]),
            way: Some(CastWay::Alternative(0)),
            cost_objects: Some(vec![blue_card]),
            ..Default::default()
        },
    );

    assert!(result.is_err());
    assert!(super::tests_support::hand(&state, ALICE).contains(&force));
    assert!(super::tests_support::hand(&state, ALICE).contains(&blue_card));
}

#[test]
fn drown_in_the_loch_cannot_target_a_spell_above_the_graveyard_size() {
    let mut state = game();
    let frog = in_hand(&mut state, BOB, "Psychic Frog");
    let drown = in_hand(&mut state, ALICE, "Drown in the Loch");
    add_mana(&mut state, BOB, ManaType::Blue, 1);
    add_mana(&mut state, BOB, ManaType::Black, 1);
    add_mana(&mut state, ALICE, ManaType::Blue, 1);
    add_mana(&mut state, ALICE, ManaType::Black, 1);
    bob_casts(&mut state);
    cast(&mut state, BOB, frog, vec![]).unwrap();
    alice_has_priority(&mut state);

    assert!(cast(&mut state, ALICE, drown, vec![object(frog)]).is_err());
}

#[test]
fn toxic_deluge_asks_for_an_x_up_to_the_casters_life() {
    let mut state = game();
    let deluge = in_hand(&mut state, ALICE, "Toxic Deluge");
    add_mana(&mut state, ALICE, ManaType::Black, 3);

    cast(&mut state, ALICE, deluge, vec![]).unwrap();

    let decision = state.pending_decision.as_ref().expect("the choice of X");
    assert_eq!(
        decision.kind,
        crate::game::state::DecisionKind::ChooseNumber {
            min: 0,
            max: STARTING_LIFE as u32
        }
    );
}
