use super::coverage::{Coverage, Line};
use super::guests::{escapee, evoker};
use super::matchup::{Deck, Matchup, SEATS};
use crate::engine::actions::cast_spell_with;
use crate::engine::actions::tests_support::{in_hand, main_phase_game};
use crate::game::card::ObjectId;
use crate::game::casting::{CastRequest, CastWay};
use crate::game::mana::ManaType;
use crate::game::stack::SpellTarget;
use crate::game::state::GameState;

const ALICE: &str = "alice";
const BOB: &str = "bob";

fn add_mana(state: &mut GameState, player: &str, amount: u32) {
    let types = [
        ManaType::Colorless,
        ManaType::White,
        ManaType::Blue,
        ManaType::Black,
        ManaType::Red,
        ManaType::Green,
    ];
    if let Some(player) = state.get_player_mut(player) {
        for mana_type in types {
            player.mana_pool.add(mana_type, amount);
        }
    }
}

fn cast(state: &mut GameState, object_id: ObjectId, way: CastWay, targets: Vec<SpellTarget>) {
    cast_spell_with(
        state,
        ALICE,
        CastRequest {
            object_id,
            targets: Some(targets),
            way: Some(way),
            ..Default::default()
        },
    )
    .unwrap();
}

fn covered(coverage: &Coverage, card: &str, line: Line) -> bool {
    coverage.played.contains(card) && coverage.lines.get(&line).is_some_and(|count| *count > 0)
}

#[test]
fn the_coverage_counts_evoke_and_dash_casts() {
    let mut state = main_phase_game();
    let evoker = in_hand(&mut state, ALICE, evoker());
    add_mana(&mut state, ALICE, 4);
    cast(&mut state, evoker, CastWay::Alternative(0), vec![]);
    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, super::guests::EVOKER, Line::Evoke));

    let mut state = main_phase_game();
    let ragavan = in_hand(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Ragavan, Nimble Pilferer")
            .unwrap()
            .clone(),
    );
    add_mana(&mut state, ALICE, 2);
    cast(&mut state, ragavan, CastWay::Alternative(0), vec![]);
    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, "Ragavan, Nimble Pilferer", Line::Dash));
}

#[test]
fn the_coverage_counts_kicker_and_a_split_card() {
    let mut state = main_phase_game();
    let chant = in_hand(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Orim's Chant").unwrap().clone(),
    );
    add_mana(&mut state, ALICE, 2);
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: chant,
            targets: Some(vec![SpellTarget::Player(BOB.into())]),
            optional_costs: Some(vec![0]),
            ..Default::default()
        },
    )
    .unwrap();
    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, "Orim's Chant", Line::Kicker));

    let mut state = main_phase_game();
    let wear = in_hand(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Wear // Tear").unwrap().clone(),
    );
    add_mana(&mut state, ALICE, 3);
    let artifact = crate::engine::actions::tests_support::on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Mind Stone").unwrap().clone(),
    );
    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear,
            targets: Some(vec![SpellTarget::Object(artifact)]),
            modes: Some(vec![0]),
            way: Some(CastWay::Normal),
            ..Default::default()
        },
    )
    .unwrap();
    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, "Wear // Tear", Line::SplitHalf));
    assert!(!coverage.lines.contains_key(&Line::Fused));
}

#[test]
fn the_coverage_counts_a_fused_split_card() {
    let mut state = main_phase_game();
    let wear = in_hand(
        &mut state,
        ALICE,
        crate::cards::card_by_name("Wear // Tear").unwrap().clone(),
    );
    add_mana(&mut state, ALICE, 3);
    let artifact = crate::engine::actions::tests_support::on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Mind Stone").unwrap().clone(),
    );
    let enchantment = crate::engine::actions::tests_support::on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Blood Moon").unwrap().clone(),
    );

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: wear,
            targets: Some(vec![
                SpellTarget::Object(artifact),
                SpellTarget::Object(enchantment),
            ]),
            modes: Some(vec![2]),
            ..Default::default()
        },
    )
    .unwrap();

    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, "Wear // Tear", Line::Fused));
}

#[test]
fn a_wish_takes_the_chosen_card_out_of_the_sideboard() {
    let mut state = main_phase_game();
    let artifact = crate::engine::actions::tests_support::on_battlefield(
        &mut state,
        BOB,
        crate::cards::card_by_name("Mind Stone").unwrap().clone(),
    );
    let mut coverage = Coverage::default();

    coverage.observe_wish(&state, &crate::game::state::DecisionAnswer::Objects(vec![]));
    assert!(!coverage.lines.contains_key(&Line::WishFromSideboard));

    state.battlefield.remove(&artifact);
    state
        .player_zones
        .get_mut(BOB)
        .unwrap()
        .sideboard
        .insert(artifact);
    coverage.observe_wish(
        &state,
        &crate::game::state::DecisionAnswer::Objects(vec![SpellTarget::Object(artifact)]),
    );
    assert_eq!(coverage.lines[&Line::WishFromSideboard], 1);
    assert!(coverage.wished.contains("Mind Stone"));
}

#[test]
fn the_matchups_use_the_two_seats() {
    assert_eq!(SEATS, ["seat-1", "seat-2"]);
    let _ = Matchup {
        first: Deck::BorosEnergy,
        second: Deck::EldraziTron,
    };
}

#[test]
fn the_guest_escape_card_casts_from_the_graveyard() {
    let mut state = main_phase_game();
    let escapee = crate::game::state::tests_helper::add_object(&mut state, ALICE, escapee());
    let first = crate::game::state::tests_helper::add_object(
        &mut state,
        ALICE,
        crate::game::card::CardDefinition::default(),
    );
    let second = crate::game::state::tests_helper::add_object(
        &mut state,
        ALICE,
        crate::game::card::CardDefinition::default(),
    );
    for card in [escapee, first, second] {
        state.move_object(card, crate::game::zone::ZoneType::Graveyard);
    }
    add_mana(&mut state, ALICE, 2);

    cast_spell_with(
        &mut state,
        ALICE,
        CastRequest {
            object_id: escapee,
            targets: Some(vec![]),
            way: Some(CastWay::Alternative(0)),
            cost_objects: Some(vec![first, second]),
            ..Default::default()
        },
    )
    .unwrap();

    let mut coverage = Coverage::default();
    coverage.observe_stack(&state);
    assert!(covered(&coverage, super::guests::ESCAPEE, Line::Escape));
}
